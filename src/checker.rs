use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use chrono::Local;

use crate::cli::USER_AGENT;
use crate::settings::SharedSettings;

pub struct CheckResult {
    pub success: bool,
    pub elapsed_secs: f64,
    pub label: String,
    pub timestamp: chrono::DateTime<Local>,
}

pub struct Stats {
    pub min: f64,
    pub max: f64,
    pub avg: f64,
}

pub enum CheckUpdate {
    Result {
        result: CheckResult,
        consecutive: u32,
        attempt: u32,
    },
    AlertStatus(String),
    Done,
}

pub fn check_once(
    client: &reqwest::blocking::Client,
    url: &str,
    search_text: Option<&str>,
) -> CheckResult {
    let start = Instant::now();
    let timestamp = Local::now();
    match client.get(url).send() {
        Ok(resp) => {
            let elapsed = start.elapsed().as_secs_f64();
            let status = resp.status();
            if !status.is_success() {
                return CheckResult {
                    success: false,
                    elapsed_secs: elapsed,
                    label: format!("HTTP {} (unexpected)", status.as_u16()),
                    timestamp,
                };
            }
            match resp.text() {
                Ok(body) => {
                    if body.len() < 100 {
                        return CheckResult {
                            success: false,
                            elapsed_secs: elapsed,
                            label: "Response too small".into(),
                            timestamp,
                        };
                    }
                    if let Some(needle) = search_text {
                        if !body.contains(needle) {
                            return CheckResult {
                                success: false,
                                elapsed_secs: elapsed,
                                label: format!("Search text \"{}\" not found", needle),
                                timestamp,
                            };
                        }
                    }
                    CheckResult {
                        success: true,
                        elapsed_secs: elapsed,
                        label: format!("HTTP {}", status.as_u16()),
                        timestamp,
                    }
                }
                Err(e) => CheckResult {
                    success: false,
                    elapsed_secs: elapsed,
                    label: format!("Body read error: {e}"),
                    timestamp,
                },
            }
        }
        Err(e) => {
            let elapsed = start.elapsed().as_secs_f64();
            let label = categorize_error(&e);
            CheckResult {
                success: false,
                elapsed_secs: elapsed,
                label,
                timestamp,
            }
        }
    }
}

fn categorize_error(e: &reqwest::Error) -> String {
    if e.is_timeout() {
        return "TIMEOUT".into();
    }
    if e.is_connect() {
        let msg = e.to_string().to_lowercase();
        if msg.contains("dns") || msg.contains("resolve") || msg.contains("name") {
            return format!("DNS resolution failure: {e}");
        }
        if msg.contains("refused") {
            return "Connection refused".into();
        }
        return format!("Connection error: {e}");
    }
    let msg = e.to_string().to_lowercase();
    if msg.contains("tls") || msg.contains("ssl") || msg.contains("certificate") {
        return format!("TLS/SSL error: {e}");
    }
    format!("ERROR: {e}")
}

fn build_client(timeout: u64) -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(timeout))
        .user_agent(USER_AGENT)
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .expect("Failed to build HTTP client")
}

/// Run checks using shared settings. Reads count/delay/search/timeout from the
/// shared settings on each iteration so changes take effect immediately.
pub fn run_checks_shared(
    url: &str,
    settings: &SharedSettings,
    running: &AtomicBool,
    tx: &mpsc::Sender<CheckUpdate>,
) {
    let initial_timeout = settings.lock().unwrap().timeout;
    let mut client = build_client(initial_timeout);
    let mut current_timeout = initial_timeout;

    let mut consecutive: u32 = 0;
    let mut attempt: u32 = 0;

    loop {
        if !running.load(Ordering::Relaxed) {
            return;
        }

        let (count, delay, search, timeout) = {
            let s = settings.lock().unwrap();
            (s.count, s.delay, s.search.clone(), s.timeout)
        };

        // Rebuild client if timeout changed
        if timeout != current_timeout {
            client = build_client(timeout);
            current_timeout = timeout;
        }

        if consecutive >= count {
            break;
        }

        attempt += 1;
        let result = check_once(&client, url, search.as_deref());

        if result.success {
            consecutive += 1;
        } else {
            consecutive = 0;
        }

        if tx
            .send(CheckUpdate::Result {
                result,
                consecutive,
                attempt,
            })
            .is_err()
        {
            return;
        }

        // Re-read count in case it changed
        let current_count = settings.lock().unwrap().count;
        if consecutive >= current_count {
            break;
        }

        let total_ms = (delay * 1000.0) as u64;
        let mut slept: u64 = 0;
        while slept < total_ms {
            if !running.load(Ordering::Relaxed) {
                return;
            }
            let chunk = std::cmp::min(250, total_ms - slept);
            std::thread::sleep(Duration::from_millis(chunk));
            slept += chunk;
        }
    }

    let _ = tx.send(CheckUpdate::Done);
}

/// Run checks with fixed parameters (for CLI mode).
pub fn run_checks(
    client: &reqwest::blocking::Client,
    url: &str,
    count: u32,
    delay: f64,
    search: Option<&str>,
    running: &AtomicBool,
    tx: &mpsc::Sender<CheckUpdate>,
) {
    let mut consecutive: u32 = 0;
    let mut attempt: u32 = 0;

    while consecutive < count {
        if !running.load(Ordering::Relaxed) {
            return;
        }
        attempt += 1;
        let result = check_once(client, url, search);

        if result.success {
            consecutive += 1;
        } else {
            consecutive = 0;
        }

        if tx
            .send(CheckUpdate::Result {
                result,
                consecutive,
                attempt,
            })
            .is_err()
        {
            return;
        }

        if consecutive < count {
            let total_ms = (delay * 1000.0) as u64;
            let mut slept: u64 = 0;
            while slept < total_ms {
                if !running.load(Ordering::Relaxed) {
                    return;
                }
                let chunk = std::cmp::min(250, total_ms - slept);
                std::thread::sleep(Duration::from_millis(chunk));
                slept += chunk;
            }
        }
    }

    let _ = tx.send(CheckUpdate::Done);
}

pub fn compute_stats(results: &[CheckResult]) -> Stats {
    if results.is_empty() {
        return Stats {
            min: 0.0,
            max: 0.0,
            avg: 0.0,
        };
    }
    let times: Vec<f64> = results.iter().map(|r| r.elapsed_secs).collect();
    Stats {
        min: times.iter().cloned().fold(f64::INFINITY, f64::min),
        max: times.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
        avg: times.iter().sum::<f64>() / times.len() as f64,
    }
}
