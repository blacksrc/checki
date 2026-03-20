mod alert;
mod checker;
mod cli;
mod settings;
mod tui;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use chrono::Local;
use clap::Parser;
use colored::Colorize;

use checker::{compute_stats, CheckUpdate};
use cli::{Args, USER_AGENT};

fn main() {
    let args = Args::parse();
    let _ = dotenvy::dotenv();

    let running = Arc::new(AtomicBool::new(true));
    let r = Arc::clone(&running);
    ctrlc::set_handler(move || {
        r.store(false, Ordering::Relaxed);
    })
    .expect("Failed to set Ctrl+C handler");

    let url = cli::get_url(&args);

    if args.tui {
        let shared = settings::shared(&args);
        let log_path = args.log.clone();
        if let Err(e) = tui::run_tui(url, shared, log_path, running) {
            eprintln!("{} TUI error: {}", "[!]".red(), e);
            std::process::exit(1);
        }
        return;
    }

    // ── CLI mode ─────────────────────────────────────────────────────────────

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(args.timeout))
        .user_agent(USER_AGENT)
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .expect("Failed to build HTTP client");

    println!();
    println!("{}", format!("checki — {}", url).cyan().bold());
    let search_info = if let Some(ref s) = args.search {
        format!(", search for \"{}\"", s)
    } else {
        String::new()
    };
    println!(
        "{}",
        format!(
            "Requirement   : {} successful loads, each within {}s{}",
            args.count, args.timeout, search_info
        )
        .dimmed()
    );
    println!("{}", "─".repeat(60).dimmed());

    let (tx, rx) = mpsc::channel::<CheckUpdate>();
    let check_url = url.clone();
    let count = args.count;
    let delay = args.delay;
    let search = args.search.clone();
    let check_running = Arc::clone(&running);

    std::thread::spawn(move || {
        checker::run_checks(
            &client,
            &check_url,
            count,
            delay,
            search.as_deref(),
            &check_running,
            &tx,
        );
    });

    let mut results = Vec::new();
    for update in &rx {
        match update {
            CheckUpdate::Result {
                result,
                consecutive,
                attempt,
            } => {
                let icon = if result.success {
                    "✓".green()
                } else {
                    "✗".red()
                };
                let status = format!("({}/{} consecutive)", consecutive, args.count);
                let timing = format!("({:.2}s)", result.elapsed_secs);
                println!(
                    "  [{}] Attempt {}  {}  {}  {}",
                    icon,
                    attempt,
                    status.dimmed(),
                    result.label,
                    timing.dimmed()
                );
                results.push(result);
            }
            CheckUpdate::Done => break,
            _ => {}
        }
    }

    let total = results.len();
    let passed = results.iter().filter(|r| r.success).count();
    let stats = compute_stats(&results);

    println!("{}", "─".repeat(60).dimmed());
    println!("{}", "Statistics:".bold());
    println!(
        "  Min: {:.2}s  Max: {:.2}s  Avg: {:.2}s",
        stats.min, stats.max, stats.avg
    );
    println!(
        "  Total attempts: {}  Passed: {}/{}",
        total,
        passed.to_string().green(),
        total
    );
    println!("  Result : {}", "HEALTHY".green().bold());

    let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S");
    let detail_lines: String = results
        .iter()
        .enumerate()
        .map(|(i, r)| format!("  {}. {} — {:.2}s", i + 1, r.label, r.elapsed_secs))
        .collect::<Vec<_>>()
        .join("\n");
    let notification_body = format!(
        "All {} page loads succeeded within {}s each.\nChecked at {}\n\n{}",
        args.count, args.timeout, timestamp, detail_lines
    );

    // Sound
    if !args.no_sound {
        alert::sound::play_beep_blocking(&running);
        running.store(true, Ordering::Relaxed);
    }

    // Notification
    if !args.no_notify {
        alert::notify::send_notification(
            "Website HEALTHY ✓",
            &format!("{}\n{}", url, notification_body),
            "normal",
        );
    }

    // Email
    if let Some(ref recipient) = args.email {
        let sender_email = std::env::var("SENDER_EMAIL").unwrap_or_default();
        let sender_password = std::env::var("SENDER_PASSWORD").unwrap_or_default();
        if sender_email.is_empty() || sender_password.is_empty() {
            eprintln!(
                "{} Email requested but SENDER_EMAIL / SENDER_PASSWORD not set in .env",
                "[!]".yellow()
            );
        } else {
            let subject = format!("Website HEALTHY: {}", url);
            match alert::email::send_email(
                recipient,
                &subject,
                &notification_body,
                &sender_email,
                &sender_password,
            ) {
                Ok(()) => println!("{}", "[✓] Email sent.".green()),
                Err(e) => eprintln!("{} Email failed: {}", "[!]".yellow(), e),
            }
        }
    }

    // Log
    if let Some(ref log_path) = args.log {
        alert::log::append_log(log_path, &url, &results);
    }
}
