use std::{path::PathBuf, process::ExitCode};
fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.is_empty() || args[0] == "--help" {
        println!(
            "BeforeSend 0.3.0 — local file privacy preflight\nUsage: beforesend --demo | beforesend scan FILE [FILE...] | beforesend scan-summary FILE [FILE...] | beforesend clean-image INPUT OUTPUT\nJSON output only. Exit 2 if any file needs review or is partly inspected. Exit 1 for invalid usage. No original file is modified."
        );
        return ExitCode::SUCCESS;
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
    let reports = if args[0] == "--demo" && args.len() == 1 {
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
