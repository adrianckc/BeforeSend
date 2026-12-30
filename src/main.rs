use std::{path::PathBuf, process::ExitCode};
fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.is_empty() || args[0] == "--help" {
        println!(
            "BeforeSend 0.1.0 — local file privacy preflight\nUsage: beforesend --demo | beforesend scan FILE [FILE...]\nJSON output only. Exit 2 if any file needs review or is partly inspected. Exit 1 for invalid usage. No original file is modified."
        );
        return ExitCode::SUCCESS;
    }
    let reports = if args[0] == "--demo" && args.len() == 1 {
        beforesend::demo()
    } else if args[0] == "scan" && args.len() > 1 && args.len() <= 51 {
        args[1..]
            .iter()
            .map(|p| beforesend::inspect_file(&PathBuf::from(p)))
            .collect()
    } else {
        eprintln!("Invalid usage. Select 1–50 files explicitly; see --help.");
        return ExitCode::FAILURE;
    };
    let result: Vec<_> = reports
        .iter()
        .map(|r| serde_json::json!({"status":r.status(),"report":r}))
        .collect();
    println!("{}", serde_json::to_string_pretty(&result).unwrap());
    if reports.iter().any(|r| r.status() != "no_findings") {
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    }
}
