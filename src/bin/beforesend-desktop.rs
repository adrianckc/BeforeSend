#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#[cfg(not(windows))]
fn main() {
    eprintln!("Desktop is Windows-only. Use beforesend scan FILE or clean-image INPUT OUTPUT.")
}
#[cfg(windows)]
fn main() {
    if let Err(e) = run() {
        eprintln!("Could not start desktop: {e}");
        rfd::MessageDialog::new().set_title("BeforeSend").set_description("Could not start BeforeSend. Check that Microsoft Edge WebView2 Runtime is installed.").show();
    }
}
#[cfg(windows)]
fn run() -> Result<(), Box<dyn std::error::Error>> {
    use beforesend::{Report, clean::CopyReport};
    use std::path::PathBuf;
    use tao::{
        dpi::LogicalSize,
        event::{Event, WindowEvent},
        event_loop::{ControlFlow, EventLoopBuilder},
        window::WindowBuilder,
    };
    use wry::{DragDropEvent, NewWindowResponse, WebViewBuilder};
    enum Message {
        Ready,
        Choose,
        Demo,
        Save,
        SaveSummary,
        Clean,
        Files(Vec<PathBuf>),
        Done(Vec<Report>, Option<PathBuf>),
        CopyDone(Result<Box<CopyReport>, String>),
    }
    let mut startup = std::env::args_os().skip(1).collect::<Vec<_>>();
    let mut initial = if startup.first().is_some_and(|s| s == "--open") {
        startup.remove(0);
        startup.into_iter().map(PathBuf::from).collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let event_loop = EventLoopBuilder::<Message>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let ipc = proxy.clone();
    let drops = proxy.clone();
    let window = WindowBuilder::new()
        .with_title("BeforeSend | File privacy preflight")
        .with_inner_size(LogicalSize::new(1080., 760.))
        .with_min_inner_size(LogicalSize::new(760., 560.))
        .build(&event_loop)?;
    let view = WebViewBuilder::new()
        .with_html(include_str!("../ui.html"))
        .with_navigation_handler(|url| url == "about:blank" || url.starts_with("data:text/html"))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_ipc_handler(move |req| {
            let _ = match req.body().as_str() {
                "ready" => ipc.send_event(Message::Ready),
                "choose" => ipc.send_event(Message::Choose),
                "demo" => ipc.send_event(Message::Demo),
                "save" => ipc.send_event(Message::Save),
                "save-summary" => ipc.send_event(Message::SaveSummary),
                "clean" => ipc.send_event(Message::Clean),
                _ => return,
            };
        })
        .with_drag_drop_handler(move |e| {
            if let DragDropEvent::Drop { paths, .. } = e {
                let _ = drops.send_event(Message::Files(paths));
            }
            true
        })
        .build(&window)?;
    let mut reports = Vec::<Report>::new();
    let mut source = None::<PathBuf>;
    let mut copy = None::<Box<CopyReport>>;
    let mut busy = false;
    let show = |r: &[Report], enabled: bool| {
        let data: Vec<_> = r
            .iter()
            .map(|x| serde_json::json!({"status":x.status(),"report":x}))
            .collect();
        format!(
            "window.receive({},{});",
            serde_json::to_string(&data).unwrap(),
            enabled
        )
    };
    let notice = |s: &str| format!("window.notice({});", serde_json::to_string(s).unwrap());
    event_loop.run(move |event,_,flow|{
        *flow=ControlFlow::Wait;
        match event{
            Event::WindowEvent{event:WindowEvent::CloseRequested,..}=>*flow=ControlFlow::Exit,
            Event::UserEvent(Message::Ready) if !initial.is_empty()=>{let _=proxy.send_event(Message::Files(std::mem::take(&mut initial)));}
            Event::UserEvent(Message::Choose) if !busy=>{
                if let Some(paths)=rfd::FileDialog::new().set_parent(&window).set_title("Select files to inspect - originals stay unchanged").pick_files(){let _=proxy.send_event(Message::Files(paths));}
            }
            Event::UserEvent(Message::Demo) if !busy=>{let _=proxy.send_event(Message::Done(beforesend::demo(),None));}
            Event::UserEvent(Message::Files(paths)) if !busy=>{
                if paths.is_empty(){return}
                if paths.len()>50{let _=view.evaluate_script(&notice("Select at most 50 files per batch."));return}
                busy=true;let _=view.evaluate_script("window.busy(true);");
                let tx=proxy.clone();
                std::thread::spawn(move ||{
                    let candidate=if paths.len()==1{Some(paths[0].clone())}else{None};
                    let r=std::panic::catch_unwind(||paths.iter().map(|p|beforesend::inspect_file(p)).collect()).unwrap_or_default();
                    let _=tx.send_event(Message::Done(r,candidate));
                });
            }
            Event::UserEvent(Message::Done(r,p))=>{
                busy=false;reports=r;copy=None;
                source=p.filter(|_|reports.len()==1&&!reports[0].sha256.is_empty()&&matches!(reports[0].format,"JPEG"|"PNG"));
                let _=view.evaluate_script(&show(&reports,source.is_some()));
                if reports.is_empty(){let _=view.evaluate_script(&notice("Inspection returned no report. Do not assume files were checked."));}
            }
            Event::UserEvent(Message::Clean) if !busy && source.is_some()=>{
                let input=source.as_ref().unwrap().clone();
                let ext=input.extension().and_then(|s|s.to_str()).unwrap_or("png");
                let proposed=format!("{}.cleaned.{}",input.file_stem().unwrap_or_default().to_string_lossy(),ext);
                let format=reports[0].format;let checksum=reports[0].sha256.clone();
                if let Some(output)=rfd::FileDialog::new().set_parent(&window).set_title("Create a new metadata-cleaned copy (original stays unchanged)").set_file_name(proposed).add_filter(format,&[ext]).save_file(){
                    busy=true;let _=view.evaluate_script("window.busy(true);");
                    let tx=proxy.clone();
                    std::thread::spawn(move ||{
                        let result=std::panic::catch_unwind(||beforesend::clean::clean_image_file(&input,&output,Some(&checksum))).map_err(|_|"Copy failed unexpectedly. Do not share the output.".to_string()).and_then(|r|r.map(Box::new).map_err(|e|e.to_string()));
                        let _=tx.send_event(Message::CopyDone(result));
                    });
                }
            }
            Event::UserEvent(Message::CopyDone(result))=>{
                busy=false;
                match result {
                    Ok(r)=>{reports=vec![r.source.clone(),r.output.clone()];let removed=r.removed.len();let blocks=serde_json::to_string(&r.removed).unwrap();copy=Some(r);source=None;let _=view.evaluate_script(&show(&reports,false));let _=view.evaluate_script(&format!("window.copySummary({blocks});"));let _=view.evaluate_script(&notice(&format!("New copy written and read back. {removed} selected metadata block(s) removed. Review both reports; output remains PARTIAL, not certified anonymous.")));}
                    Err(e)=>{let _=view.evaluate_script(&show(&reports,source.is_some()));let _=view.evaluate_script(&notice(&format!("Copy refused or failed: {e}")));}
                }
            }
            Event::UserEvent(Message::Save) if !busy&&!reports.is_empty()=>{
                if let Some(path)=rfd::FileDialog::new().set_parent(&window).set_title("Save privacy report (contains filenames)").set_file_name("BeforeSend.user-report.json").add_filter("JSON report",&["json"]).save_file(){
                    let result:Vec<_>=reports.iter().map(|r|serde_json::json!({"status":r.status(),"report":r})).collect();
                    let data=if let Some(ref c)=copy{serde_json::to_vec_pretty(c).unwrap()}else{serde_json::to_vec_pretty(&result).unwrap()};
                    let ok=beforesend::summary::save_new_json(&path,&data).is_ok();
                    let _=view.evaluate_script(&notice(if ok{"Detailed report saved. Review filenames, paths and hashes before forwarding."}else{"Could not save. Choose a new .json filename; failed writes may leave an incomplete file."}));
                }
            }
            Event::UserEvent(Message::SaveSummary) if !busy&&!reports.is_empty()=>{
                if let Some(path)=rfd::FileDialog::new().set_parent(&window).set_title("Save aggregate summary (no filenames or hashes)").set_file_name("BeforeSend.summary.json").add_filter("JSON summary",&["json"]).save_file(){
                    let data=serde_json::to_vec_pretty(&beforesend::summary::summarize(&reports)).unwrap();
                    let ok=beforesend::summary::save_new_json(&path,&data).is_ok();
                    let _=view.evaluate_script(&notice(if ok{"Aggregate summary saved. Counts may still reveal context; review before sharing."}else{"Could not save summary. Choose a new .json filename. A failed write may leave an incomplete file."}));
                }
            }
            _=>{}
        }
    });
}
