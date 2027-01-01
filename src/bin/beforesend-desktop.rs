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
        ChooseFolder,
        FolderDone(Option<beforesend::bundle::Bundle>),
        Demo,
        Save,
        SaveSummary,
        Clean,
        OfficeCopy,
        Ocr,
        Advisory,
        AdvisoryDone(Result<Vec<beforesend::advisory::Hint>, String>),
        Preview,
        PreviewDone(Result<String, String>),
        Mask(Vec<[u32; 4]>),
        Files(Vec<PathBuf>),
        Done(Vec<Report>, Vec<PathBuf>),
        Batch,
        Cancel,
        Progress(usize),
        BatchDone(Result<Vec<beforesend::batch::Item>, String>),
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
                "choose-folder" => ipc.send_event(Message::ChooseFolder),
                "demo" => ipc.send_event(Message::Demo),
                "save" => ipc.send_event(Message::Save),
                "save-summary" => ipc.send_event(Message::SaveSummary),
                "batch" => ipc.send_event(Message::Batch),
                "cancel" => ipc.send_event(Message::Cancel),
                "ocr" => ipc.send_event(Message::Ocr),
                "advisory" => ipc.send_event(Message::Advisory),
                "preview" => ipc.send_event(Message::Preview),
                s if s.starts_with("mask:") && s.len() <= 1024 => {
                    let Ok(rects) = serde_json::from_str::<Vec<[u32; 4]>>(&s[5..]) else {
                        return;
                    };
                    if !(1..=32).contains(&rects.len()) {
                        return;
                    }
                    ipc.send_event(Message::Mask(rects))
                }
                "clean" => ipc.send_event(Message::Clean),
                "office-copy" => ipc.send_event(Message::OfficeCopy),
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
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    let cancel = Arc::new(AtomicBool::new(false));
    let mut selection = Vec::new();
    let mut batch = None;
    let mut folder_report: Option<beforesend::bundle::Bundle> = None;
    let mut editing = false;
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
    let office_selected = |p: &[PathBuf], r: &[Report]| {
        p.len() == 1 && r.len() == 1 && beforesend::office_copy::can_offer(&r[0])
    };
    let notice = |s: &str| format!("window.notice({});", serde_json::to_string(s).unwrap());
    let handler = move |event: Event<'_, Message>,
                        _: &tao::event_loop::EventLoopWindowTarget<Message>,
                        flow: &mut ControlFlow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *flow = ControlFlow::Exit,
            Event::UserEvent(Message::Ready) if !initial.is_empty() => {
                let _ = proxy.send_event(Message::Files(std::mem::take(&mut initial)));
            }
            Event::UserEvent(Message::Choose) if !busy => {
                if let Some(paths) = rfd::FileDialog::new()
                    .set_parent(&window)
                    .set_title("Select files to inspect - originals stay unchanged")
                    .pick_files()
                {
                    let _ = proxy.send_event(Message::Files(paths));
                }
            }
            Event::UserEvent(Message::ChooseFolder) if !busy => {
                if let Some(folder) = rfd::FileDialog::new()
                    .set_parent(&window)
                    .set_title("Select one local folder for read-only inspection")
                    .pick_folder()
                {
                    busy = true;
                    let _ = view.evaluate_script("window.busy(true);window.notice('Inspecting selected folder within explicit limits…');");
                    let tx = proxy.clone();
                    std::thread::spawn(move || {
                        let result =
                            std::panic::catch_unwind(|| beforesend::bundle::scan_folder(&folder))
                                .ok();
                        let _ = tx.send_event(Message::FolderDone(result));
                    });
                }
            }
            Event::UserEvent(Message::FolderDone(result)) => {
                busy = false;
                copy = None;
                batch = None;
                source = None;
                editing = false;
                selection.clear();
                reports = result
                    .as_ref()
                    .map(|b| b.reports.clone())
                    .unwrap_or_default();
                folder_report = result;
                let _ = view.evaluate_script(&show(&reports, false));
                let _ = view.evaluate_script(&notice(if folder_report.is_some() {
                    "Folder preflight finished. Read-only; always PARTIAL. Review folder coverage and high findings."
                } else {
                    "Folder inspection failed. No report; do not assume files were checked."
                }));
            }
            Event::UserEvent(Message::Demo) if !busy => {
                let _ = proxy.send_event(Message::Done(beforesend::demo(), vec![]));
            }
            Event::UserEvent(Message::Files(paths)) if !busy => {
                if paths.is_empty() {
                    return;
                }
                if paths.len() > 50 {
                    let _ = view.evaluate_script(&notice("Select at most 50 files per batch."));
                    return;
                }
                busy = true;
                let _ = view.evaluate_script("window.busy(true);");
                let tx = proxy.clone();
                std::thread::spawn(move || {
                    let r = std::panic::catch_unwind(|| {
                        paths.iter().map(|p| beforesend::inspect_file(p)).collect()
                    })
                    .unwrap_or_default();
                    let _ = tx.send_event(Message::Done(r, paths));
                });
            }
            Event::UserEvent(Message::Done(r, p)) => {
                busy = false;
                folder_report = None;
                reports = r;
                copy = None;
                editing = false;
                batch = None;
                selection = p;
                source = selection.first().cloned().filter(|_| {
                    reports.len() == 1
                        && !reports[0].sha256.is_empty()
                        && matches!(reports[0].format, "JPEG" | "PNG")
                });
                let _ = view.evaluate_script(&show(&reports, source.is_some()));
                if office_selected(&selection, &reports) {
                    let _ = view.evaluate_script("window.allowOffice();");
                }
                if selection.len() > 1 && selection.len() == reports.len() {
                    let _ = view.evaluate_script("window.allowBatch();");
                }
                if !selection.is_empty() && selection.len() == reports.len() {
                    let _ = view.evaluate_script("window.allowAdvisory();");
                }
                if reports.is_empty() {
                    let _ = view.evaluate_script(&notice(
                        "Inspection returned no report. Do not assume files were checked.",
                    ));
                }
            }
            Event::UserEvent(Message::Advisory)
                if !busy
                    && !selection.is_empty()
                    && selection.len() == reports.len()
                    && copy.is_none()
                    && batch.is_none() =>
            {
                if let Some(python) = rfd::FileDialog::new()
                    .set_parent(&window)
                    .set_title("Select your trusted local Python with Magika 1.0.3")
                    .add_filter("Python executable", &["exe"])
                    .pick_file()
                {
                    busy = true;
                    let _ = view.evaluate_script("window.advisoryBusy();");
                    let paths = selection.clone();
                    let scans = reports.clone();
                    let tx = proxy.clone();
                    std::thread::spawn(move || {
                        let result = std::panic::catch_unwind(|| {
                            beforesend::advisory::scan(&python, &paths, &scans)
                        })
                        .unwrap_or(Err(
                            "Type advisory unavailable. Existing privacy report is unchanged.",
                        ))
                        .map_err(str::to_string);
                        let _ = tx.send_event(Message::AdvisoryDone(result));
                    });
                }
            }
            Event::UserEvent(Message::AdvisoryDone(result)) => {
                busy = false;
                let _ = view.evaluate_script(&show(&reports, source.is_some()));
                let _ = view.evaluate_script("window.allowAdvisory();");
                if office_selected(&selection, &reports) {
                    let _ = view.evaluate_script("window.allowOffice();");
                }
                if selection.len() > 1 {
                    let _ = view.evaluate_script("window.allowBatch();");
                }
                let response = match result {
                    Ok(hints) => serde_json::json!({"hints": hints}),
                    Err(message) => serde_json::json!({"error": message}),
                };
                let _ = view.evaluate_script(&format!("window.advisoryResult({response});"));
            }
            Event::UserEvent(Message::Batch)
                if !busy && selection.len() > 1 && selection.len() == reports.len() =>
            {
                if let Some(folder) = rfd::FileDialog::new()
                    .set_parent(&window)
                    .set_title("Choose destination for new image copies")
                    .pick_folder()
                {
                    busy = true;
                    cancel.store(false, Ordering::Relaxed);
                    let _ = view.evaluate_script("window.busy(true);window.progress(0);");
                    let paths = selection.clone();
                    let scans = reports.clone();
                    let stop = cancel.clone();
                    let tx = proxy.clone();
                    std::thread::spawn(move || {
                        let result = std::panic::catch_unwind(|| {
                            beforesend::batch::run(&paths, &scans, &folder, |i| {
                                let _ = tx.send_event(Message::Progress(i + 1));
                                !stop.load(Ordering::Relaxed)
                            })
                        })
                        .map_err(|_| {
                            "Unexpected batch failure. Do not share any output.".to_string()
                        })
                        .and_then(|r| r.map_err(|e| e.to_string()));
                        let _ = tx.send_event(Message::BatchDone(result));
                    });
                }
            }
            Event::UserEvent(Message::Cancel) => cancel.store(true, Ordering::Relaxed),
            Event::UserEvent(Message::Progress(i)) => {
                let _ = view.evaluate_script(&format!("window.progress({i});"));
            }
            Event::UserEvent(Message::BatchDone(result)) => {
                busy = false;
                selection.clear();
                match result {
                    Ok(items) => {
                        reports = items
                            .iter()
                            .flat_map(|item| {
                                std::iter::once(&item.source).chain(item.output.iter())
                            })
                            .cloned()
                            .collect();
                        let labels: Vec<_> = items
                            .iter()
                            .map(|i| (&i.outcome, &i.scope, i.removed.len()))
                            .collect();
                        let _ = view.evaluate_script(&show(&reports, false));
                        let _ = view.evaluate_script(&format!(
                            "window.batchSummary({});",
                            serde_json::to_string(&labels).unwrap()
                        ));
                        batch = Some(items);
                    }
                    Err(e) => {
                        let _ = view.evaluate_script(&show(&reports, false));
                        let _ = view.evaluate_script(&notice(&e));
                    }
                }
            }
            Event::UserEvent(Message::Ocr) if !busy && source.is_some() => {
                busy = true;
                let _ = view.evaluate_script("window.busy(true);");
                let input = source.clone().unwrap();
                let tx = proxy.clone();
                std::thread::spawn(move || {
                    let r = std::panic::catch_unwind(|| beforesend::pixels::ocr(&input))
                        .into_iter()
                        .collect();
                    let _ = tx.send_event(Message::Done(r, vec![input]));
                });
            }
            Event::UserEvent(Message::Preview) if !busy && source.is_some() => {
                busy = true;
                let _ = view.evaluate_script("window.busy(true);");
                let input = source.clone().unwrap();
                let checksum = reports[0].sha256.clone();
                let tx = proxy.clone();
                std::thread::spawn(move || {
                    let r = std::panic::catch_unwind(|| {
                        beforesend::pixels::preview(&input, &checksum)
                            .map(|v| serde_json::to_string(&v).unwrap())
                            .map_err(|e| e.to_string())
                    })
                    .unwrap_or_else(|_| Err("Preview failed".into()));
                    let _ = tx.send_event(Message::PreviewDone(r));
                });
            }
            Event::UserEvent(Message::PreviewDone(result)) => {
                busy = false;
                editing = result.is_ok();
                let _ = view.evaluate_script(&show(&reports, true));
                match result {
                    Ok(data) => {
                        let _ = view.evaluate_script(&format!("window.preview({data});"));
                    }
                    Err(e) => {
                        let _ = view.evaluate_script(&notice(&e));
                    }
                }
            }
            Event::UserEvent(Message::Mask(rects)) if editing && !busy && source.is_some() => {
                let input = source.clone().unwrap();
                let checksum = reports[0].sha256.clone();
                if let Some(output) = rfd::FileDialog::new()
                    .set_parent(&window)
                    .set_title("Save new masked PNG")
                    .set_file_name("masked.png")
                    .add_filter("PNG", &["png"])
                    .save_file()
                {
                    editing = false;
                    busy = true;
                    let _ = view.evaluate_script("window.busy(true);");
                    let tx = proxy.clone();
                    std::thread::spawn(move || {
                        let r = std::panic::catch_unwind(|| {
                            beforesend::pixels::mask(&input, &output, Some(&checksum), &rects)
                                .map(Box::new)
                                .map_err(|e| e.to_string())
                        })
                        .unwrap_or_else(|_| Err("Mask failed".into()))
                        .map_err(|e| format!("{e}. Do not share any incomplete output."));
                        let _ = tx.send_event(Message::CopyDone(r));
                    });
                }
            }
            Event::UserEvent(Message::OfficeCopy)
                if !busy
                    && copy.is_none()
                    && batch.is_none()
                    && office_selected(&selection, &reports) =>
            {
                let input = selection[0].clone();
                let ext = input.extension().and_then(|s| s.to_str()).unwrap_or("docx");
                let checksum = reports[0].sha256.clone();
                if let Some(output) = rfd::FileDialog::new()
                    .set_parent(&window)
                    .set_title("Confirm new Office core-properties copy - NOT anonymized")
                    .set_file_name(format!("review-copy.{ext}"))
                    .add_filter("Office document", &[ext])
                    .save_file()
                {
                    busy = true;
                    let _ = view.evaluate_script("window.busy(true);");
                    let tx = proxy.clone();
                    std::thread::spawn(move || {
                        let result = std::panic::catch_unwind(|| {
                            beforesend::office_copy::clean_office_file(&input, &output, &checksum)
                        })
                        .map_err(|_| {
                            "Office copy failed unexpectedly. Do not share output.".to_string()
                        })
                        .and_then(|r| r.map(Box::new).map_err(|e| e.to_string()));
                        let _ = tx.send_event(Message::CopyDone(result));
                    });
                }
            }
            Event::UserEvent(Message::Clean) if !busy && source.is_some() => {
                let input = source.as_ref().unwrap().clone();
                let ext = input.extension().and_then(|s| s.to_str()).unwrap_or("png");
                let proposed = format!(
                    "{}.cleaned.{}",
                    input.file_stem().unwrap_or_default().to_string_lossy(),
                    ext
                );
                let format = reports[0].format;
                let checksum = reports[0].sha256.clone();
                if let Some(output) = rfd::FileDialog::new()
                    .set_parent(&window)
                    .set_title("Create a new metadata-cleaned copy (original stays unchanged)")
                    .set_file_name(proposed)
                    .add_filter(format, &[ext])
                    .save_file()
                {
                    busy = true;
                    let _ = view.evaluate_script("window.busy(true);");
                    let tx = proxy.clone();
                    std::thread::spawn(move || {
                        let result = std::panic::catch_unwind(|| {
                            beforesend::clean::clean_image_file(&input, &output, Some(&checksum))
                        })
                        .map_err(|_| {
                            "Copy failed unexpectedly. Do not share the output.".to_string()
                        })
                        .and_then(|r| r.map(Box::new).map_err(|e| e.to_string()));
                        let _ = tx.send_event(Message::CopyDone(result));
                    });
                }
            }
            Event::UserEvent(Message::CopyDone(result)) => {
                busy = false;
                match result {
                    Ok(mut r) => {
                        // Keep opt-in OCR evidence on the verified original only.
                        if reports[0].sha256 == r.source.sha256 {
                            r.source = reports[0].clone();
                        }
                        reports = vec![r.source.clone(), r.output.clone()];
                        let masked = r.scope == beforesend::pixels::MASK_SCOPE;
                        let office = r.scope == beforesend::office_copy::SCOPE;
                        let removed = r.removed.len();
                        let blocks = serde_json::to_string(&r.removed).unwrap();
                        copy = Some(r);
                        source = None;
                        let _ = view.evaluate_script(&show(&reports, false));
                        let _ = view.evaluate_script(&format!(
                            "window.copySummary({blocks},{masked},{office});"
                        ));
                        if office {
                            let _ = view.evaluate_script(&notice("Office core properties cleared. All other member payloads verified unchanged. Review remaining content in Office; PARTIAL only."));
                        } else if masked {
                            let _ = view.evaluate_script(&notice(
                                "Mask pixels checked. Review outside selected regions.",
                            ));
                        } else {
                            let _=view.evaluate_script(&notice(&format!("New copy written and read back. {removed} selected metadata block(s) removed. Review both reports; output remains PARTIAL, not certified anonymous.")));
                        }
                    }
                    Err(e) => {
                        let _ = view.evaluate_script(&show(&reports, source.is_some()));
                        if office_selected(&selection, &reports) {
                            let _ = view.evaluate_script("window.allowOffice();");
                        }
                        let _ =
                            view.evaluate_script(&notice(&format!("Copy refused or failed: {e}")));
                    }
                }
            }
            Event::UserEvent(Message::Save) if !busy && !reports.is_empty() => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_parent(&window)
                    .set_title("Save privacy report (contains filenames)")
                    .set_file_name("BeforeSend.user-report.json")
                    .add_filter("JSON report", &["json"])
                    .save_file()
                {
                    let result: Vec<_> = reports
                        .iter()
                        .map(|r| serde_json::json!({"status":r.status(),"report":r}))
                        .collect();
                    let data = if let Some(ref f) = folder_report {
                        serde_json::to_vec_pretty(f).unwrap()
                    } else if let Some(ref b) = batch {
                        serde_json::to_vec_pretty(b).unwrap()
                    } else if let Some(ref c) = copy {
                        serde_json::to_vec_pretty(c).unwrap()
                    } else {
                        serde_json::to_vec_pretty(&result).unwrap()
                    };
                    let ok = beforesend::summary::save_new_json(&path, &data).is_ok();
                    let _=view.evaluate_script(&notice(if ok{"Detailed report saved. Review filenames, paths and hashes before forwarding."}else{"Could not save. Choose a new .json filename; failed writes may leave an incomplete file."}));
                }
            }
            Event::UserEvent(Message::SaveSummary) if !busy && !reports.is_empty() => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_parent(&window)
                    .set_title("Save aggregate summary (no filenames or hashes)")
                    .set_file_name("BeforeSend.summary.json")
                    .add_filter("JSON summary", &["json"])
                    .save_file()
                {
                    let data = if let Some(ref f) = folder_report {
                        serde_json::to_vec_pretty(&f.summary()).unwrap()
                    } else {
                        serde_json::to_vec_pretty(&beforesend::summary::summarize(&reports))
                            .unwrap()
                    };
                    let ok = beforesend::summary::save_new_json(&path, &data).is_ok();
                    let _=view.evaluate_script(&notice(if ok{"Aggregate summary saved. Counts may still reveal context; review before sharing."}else{"Could not save summary. Choose a new .json filename. A failed write may leave an incomplete file."}));
                }
            }
            _ => {}
        }
    };
    event_loop.run(handler);
}
