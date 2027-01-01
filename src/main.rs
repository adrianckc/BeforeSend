use std::{path::PathBuf, process::ExitCode};
fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.is_empty() || args[0] == "--help" {
        println!(
            "BeforeSend {} — local file privacy preflight\nUsage: beforesend --demo | beforesend scan FILE [FILE...] | beforesend scan-summary FILE [FILE...] | scan-folder FOLDER | scan-folder-summary FOLDER | beforesend clean-image INPUT OUTPUT | beforesend clean-office INPUT NEW_OUTPUT REVIEWED_SHA256 | ocr FILE | mask INPUT NEW.png X,Y,W,H [...] (Windows) | pdf-text ABS_PYTHON ABS_PACKAGES FILE | clean-batch EXISTING_FOLDER FILE [FILE...] (type q then Enter to cancel between copies)\nJSON output only. Exit 2 if any file needs review or is partly inspected. Exit 1 for invalid usage. No original file is modified.",
            env!("CARGO_PKG_VERSION")
        );
        return ExitCode::SUCCESS;
    }
    if (args[0] == "scan-folder" || args[0] == "scan-folder-summary") && args.len() == 2 {
        let bundle = beforesend::bundle::scan_folder(&PathBuf::from(&args[1]));
        let json = if args[0] == "scan-folder-summary" {
            serde_json::to_string_pretty(&bundle.summary())
        } else {
            serde_json::to_string_pretty(&bundle)
        };
        println!("{}", json.unwrap());
        // A folder-wide preflight always has scope limitations; never return clearance.
        return ExitCode::from(2);
    }
    #[cfg(windows)]
    if args[0] == "ocr" && args.len() == 2 {
        let r = beforesend::pixels::ocr(&PathBuf::from(&args[1]));
        println!("{}", serde_json::json!([{"status":r.status(),"report":r}]));
        return ExitCode::from(2);
    }
    #[cfg(windows)]
    if args[0] == "mask" && (4..=35).contains(&args.len()) {
        let rects: Option<Vec<[u32; 4]>> = args[3..]
            .iter()
            .map(|s| {
                s.to_str()?
                    .split(',')
                    .map(|v| v.parse().ok())
                    .collect::<Option<Vec<_>>>()?
                    .try_into()
                    .ok()
            })
            .collect();
        let Some(rects) = rects else {
            eprintln!("Expected X,Y,W,H");
            return ExitCode::FAILURE;
        };
        match beforesend::pixels::mask(
            &PathBuf::from(&args[1]),
            &PathBuf::from(&args[2]),
            None,
            &rects,
        ) {
            Ok(r) => {
                println!("{}", serde_json::to_string_pretty(&r).unwrap());
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("Mask refused or failed: {e}. Do not share any incomplete output.");
                return ExitCode::FAILURE;
            }
        }
    }
    if args[0] == "clean-office" && args.len() == 4 {
        let Some(digest) = args[3].to_str() else {
            return ExitCode::FAILURE;
        };
        match beforesend::office_copy::clean_office_file(
            &PathBuf::from(&args[1]),
            &PathBuf::from(&args[2]),
            digest,
        ) {
            Ok(r) => {
                println!("{}", serde_json::to_string_pretty(&r).unwrap());
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("Office copy refused or failed: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    if args[0] == "clean-image" && args.len() == 3 {
        match beforesend::clean::clean_image_file(
            &PathBuf::from(&args[1]),
            &PathBuf::from(&args[2]),
            None,
        ) {
            Ok(r) => {
                println!("{}", serde_json::to_string_pretty(&r).unwrap());
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("Copy refused or failed: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    if args[0] == "clean-batch" && (3..=52).contains(&args.len()) {
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };
        let stop = Arc::new(AtomicBool::new(false));
        let signal = stop.clone();
        std::thread::spawn(move || {
            if std::io::stdin()
                .lines()
                .map_while(Result::ok)
                .any(|l| l.trim() == "q")
            {
                signal.store(true, Ordering::Relaxed)
            }
        });
        let paths: Vec<_> = args[2..].iter().map(PathBuf::from).collect();
        let scans: Vec<_> = paths
            .iter()
            .enumerate()
            .map(|(i, p)| {
                eprintln!("Scanning {}/{}", i + 1, paths.len());
                beforesend::inspect_file(p)
            })
            .collect();
        let result = beforesend::batch::run(&paths, &scans, std::path::Path::new(&args[1]), |i| {
            eprintln!("Copy {}/{}", i + 1, paths.len());
            !stop.load(Ordering::Relaxed)
        });
        let Ok(items) = result else {
            eprintln!("Invalid batch.");
            return ExitCode::FAILURE;
        };
        println!("{}", serde_json::to_string_pretty(&items).unwrap());
        return if items.iter().all(|r| r.output.is_some()) {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    let reports = if args[0] == "pdf-text" && args.len() == 4 {
        vec![beforesend::pdf_text::scan(
            &PathBuf::from(&args[3]),
            &PathBuf::from(&args[1]),
            &PathBuf::from(&args[2]),
        )]
    } else if args[0] == "--demo" && args.len() == 1 {
        beforesend::demo()
    } else if (args[0] == "scan" || args[0] == "scan-summary") && args.len() > 1 && args.len() <= 51
    {
        args[1..]
            .iter()
            .map(|p| beforesend::inspect_file(&PathBuf::from(p)))
            .collect()
    } else {
        eprintln!("Invalid usage. Select 1–50 files explicitly; see --help.");
        return ExitCode::FAILURE;
    };
    if args[0] == "scan-summary" {
        println!(
            "{}",
            serde_json::to_string_pretty(&beforesend::summary::summarize(&reports)).unwrap()
        );
    } else {
        let result: Vec<_> = reports
            .iter()
            .map(|r| serde_json::json!({"status":r.status(),"report":r}))
            .collect();
        println!("{}", serde_json::to_string_pretty(&result).unwrap());
    }
    if reports.iter().any(|r| r.status() != "no_findings") {
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    }
}
