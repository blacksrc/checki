use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

use chrono::Local;
use colored::Colorize;

use crate::checker::{compute_stats, CheckResult};

pub fn append_log(path: &PathBuf, url: &str, results: &[CheckResult]) {
    let now = Local::now().format("%Y-%m-%d %H:%M:%S");
    let total = results.len();
    let passed = results.iter().filter(|r| r.success).count();
    let stats = compute_stats(results);
    let status = if passed == total { "HEALTHY" } else { "MIXED" };
    let line = format!(
        "{} | {} | {} | {}/{} | avg={:.2}s\n",
        now, status, url, passed, total, stats.avg
    );

    match OpenOptions::new().create(true).append(true).open(path) {
        Ok(mut f) => {
            if let Err(e) = f.write_all(line.as_bytes()) {
                eprintln!("{} Failed to write log: {}", "[!]".yellow(), e);
            } else {
                println!("{} Logged to {}", "[✓]".green(), path.display());
            }
        }
        Err(e) => {
            eprintln!("{} Failed to open log file: {}", "[!]".yellow(), e);
        }
    }
}
