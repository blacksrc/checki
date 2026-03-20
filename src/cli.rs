use std::io::{self, Write};
use std::path::PathBuf;

use clap::Parser;
use colored::Colorize;

pub const USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36";

#[derive(Parser)]
#[command(name = "checki", about = "Website availability checker")]
pub struct Args {
    /// URL to check (prompted interactively if omitted)
    pub url: Option<String>,

    /// Consecutive successes required
    #[arg(short, long, default_value_t = 5)]
    pub count: u32,

    /// Timeout per request in seconds
    #[arg(short, long, default_value_t = 5)]
    pub timeout: u64,

    /// Delay between requests in seconds
    #[arg(short, long, default_value_t = 3.0)]
    pub delay: f64,

    /// Require this text in the response body
    #[arg(short, long)]
    pub search: Option<String>,

    /// Disable alert sound
    #[arg(long)]
    pub no_sound: bool,

    /// Disable desktop notification
    #[arg(long)]
    pub no_notify: bool,

    /// Send email notification to this address
    #[arg(long)]
    pub email: Option<String>,

    /// Append results to a log file
    #[arg(long)]
    pub log: Option<PathBuf>,

    /// Launch the TUI dashboard
    #[arg(long)]
    pub tui: bool,
}

pub fn get_url(args: &Args) -> String {
    let raw = if let Some(ref u) = args.url {
        u.clone()
    } else {
        print!("Enter the URL to check: ");
        io::stdout().flush().ok();
        let mut buf = String::new();
        io::stdin().read_line(&mut buf).expect("Failed to read URL");
        buf.trim().to_string()
    };

    if raw.is_empty() {
        eprintln!("{}", "Error: no URL provided.".red());
        std::process::exit(1);
    }

    if raw.starts_with("http://") || raw.starts_with("https://") {
        raw
    } else {
        format!("https://{raw}")
    }
}
