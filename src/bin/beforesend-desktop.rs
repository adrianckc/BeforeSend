#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#[cfg(not(windows))]
fn main() {
    eprintln!("Desktop app is Windows-only; use beforesend scan FILE on other platforms.");
}
#[cfg(windows)]
fn main() {
    if let Err(e) = run() {
        eprintln!("Could not start desktop: {e}");
        rfd::MessageDialog::new().set_title("BeforeSend").set_description("BeforeSend could not start. Check that the Microsoft Edge WebView2 Runtime is installed.").show();
    }
}
#[cfg(windows)]
fn run() -> Result<(), Box<dyn std::error::Error>> {
    use std::{fs::OpenOptions, io::Write, path::PathBuf};
    use tao::{
        dpi::LogicalSize,
        event::{Event, WindowEvent},
        event_loop::{ControlFlow, EventLoopBuilder},
        window::WindowBuilder,
    };
    use wry::{DragDropEvent, NewWindowResponse, WebViewBuilder};
    enum Message {
        Choose,
        Demo,
        Save,
        Files(Vec<PathBuf>),
        Done(Vec<beforesend::Report>),
    }
    let event_loop = EventLoopBuilder::<Message>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let ipc = proxy.clone();
    let drop_proxy = proxy.clone();
    let window = WindowBuilder::new()
        .with_title("BeforeSend | File privacy preflight")
        .with_inner_size(LogicalSize::new(1080.0, 760.0))
        .with_min_inner_size(LogicalSize::new(760.0, 560.0))
        .build(&event_loop)?;
    let webview = WebViewBuilder::new()
        .with_html(include_str!("../ui.html"))
        .with_navigation_handler(|url| url == "about:blank" || url.starts_with("data:text/html"))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_ipc_handler(move |req| {
            let _ = match req.body().as_str() {
                "choose" => ipc.send_event(Message::Choose),
                "demo" => ipc.send_event(Message::Demo),
                "save" => ipc.send_event(Message::Save),
                _ => return,
            };
        })
        .with_drag_drop_handler(move |event| {
            if let DragDropEvent::Drop { paths, .. } = event {
                let _ = drop_proxy.send_event(Message::Files(paths));
            }
            true
        })
        .build(&window)?;
    let mut reports = Vec::new();
    let mut busy = false;
    let scan_proxy = proxy.clone();
    event_loop.run(move |event,_,flow|{
        *flow=ControlFlow::Wait;
        match event {
            Event::WindowEvent{event:WindowEvent::CloseRequested,..}=>*flow=ControlFlow::Exit,
            Event::UserEvent(Message::Choose) if !busy=>{
                if let Some(files)=rfd::FileDialog::new().set_title("Select files to inspect — originals stay unchanged").pick_files(){let _=proxy.send_event(Message::Files(files));}
            }
            Event::UserEvent(Message::Demo) if !busy=>{
                let _=proxy.send_event(Message::Done(beforesend::demo()));
            }
            Event::UserEvent(Message::Files(paths)) if !busy=>{
                if paths.is_empty(){return}
                if paths.len()>50 {let _=webview.evaluate_script("window.notice('Select at most 50 files per batch.');");return}
                busy=true;
                let _=webview.evaluate_script("window.busy(true);");
                let tx=scan_proxy.clone();
                std::thread::spawn(move || {
                    let result=std::panic::catch_unwind(||paths.iter().map(|p|beforesend::inspect_file(p)).collect()).unwrap_or_default();
                    let _=tx.send_event(Message::Done(result));
                });
            }
            Event::UserEvent(Message::Done(r))=>{
                busy=false;
                reports=r;
                let result:Vec<_>=reports.iter().map(|r|serde_json::json!({"status":r.status(),"report":r})).collect();
                let json=serde_json::to_string(&result).unwrap();
                let _=webview.evaluate_script(&format!("window.receive({json});"));
                if reports.is_empty(){let _=webview.evaluate_script("window.notice('Scan did not return a report. Do not assume files were checked.');");}
            }
            Event::UserEvent(Message::Save) if !busy&&!reports.is_empty()=>{
                if let Some(p)=rfd::FileDialog::new().set_title("Save privacy report (contains filenames; never credential values)").set_file_name("BeforeSend.user-report.json").add_filter("JSON report",&["json"]).save_file(){
                    let result:Vec<_>=reports.iter().map(|r|serde_json::json!({"status":r.status(),"report":r})).collect();
                    let data=serde_json::to_vec_pretty(&result).unwrap();
                    let ok=OpenOptions::new().write(true).create_new(true).open(p).and_then(|mut f|f.write_all(&data)).is_ok();
                    let msg=if ok{"Report saved. Review filenames before forwarding."}else{"Could not save (existing files are never overwritten). Choose a new filename."};
                    let _=webview.evaluate_script(&format!("window.notice({});",serde_json::to_string(msg).unwrap()));
                }
            }
            _=>{}
        }

    });
}
