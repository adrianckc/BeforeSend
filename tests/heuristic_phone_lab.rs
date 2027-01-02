use beforesend::inspect_file;
use serde::Deserialize;
use std::{fs, path::PathBuf};

#[derive(Deserialize)]
struct Fixture {
    id: String,
    text: String,
    want: bool,
}

fn check(split: &str) {
    let source = match split {
        "development" => include_str!("../experiments/heuristic-learning/development.json"),
        "holdout" => include_str!("../experiments/heuristic-learning/holdout.json"),
        _ => panic!("invalid split"),
    };
    let rows: Vec<Fixture> = serde_json::from_str(source.trim_start_matches('\u{feff}')).unwrap();
    let root = std::env::temp_dir().join(format!("beforesend-hl-{}-{}", std::process::id(), split));
    fs::create_dir(&root).unwrap();
    let naive = regex::Regex::new(r"\b[2356789][0-9]{3}[ -]?[0-9]{4}\b").unwrap();
    let mut actual = [0; 4];
    let mut simple = [0; 4];
    let index = |want, hit| match (want, hit) {
        (true, true) => 0,
        (true, false) => 1,
        (false, true) => 2,
        (false, false) => 3,
    };
    for entry in rows {
        let path: PathBuf = root.join(format!("{}.txt", entry.id));
        fs::write(&path, entry.text.as_bytes()).unwrap();
        let before = fs::read(&path).unwrap();
        let report = inspect_file(&path);
        let hit = report
            .findings
            .iter()
            .any(|f| f.code == "possible_hk_phone");
        actual[index(entry.want, hit)] += 1;
        simple[index(entry.want, naive.is_match(&entry.text))] += 1;
        assert_eq!(fs::read(&path).unwrap(), before, "source changed");
        assert!(
            !serde_json::to_string(&report)
                .unwrap()
                .contains(&entry.text),
            "matched text leaked"
        );
        assert_eq!(hit, entry.want, "fixture {}", entry.id);
        println!(
            "{} expected={} hit={} status={}",
            entry.id,
            entry.want,
            hit,
            report.status()
        );
        fs::remove_file(path).unwrap();
    }
    fs::remove_dir(root).unwrap();
    println!("split={split} native_tp_fn_fp_tn={actual:?} naive_tp_fn_fp_tn={simple:?}");
}

#[test]
fn heuristic_phone_development() {
    check("development");
}
#[test]
fn heuristic_phone_holdout() {
    check("holdout");
}
