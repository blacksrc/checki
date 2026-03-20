use std::io;
use std::process::{Command, Stdio};

use colored::Colorize;

use super::env_with_display;

pub fn send_notification(title: &str, body: &str, urgency: &str) -> bool {
    let mut env_map = env_with_display();
    if !env_map.iter().any(|(k, _)| k == "DBUS_SESSION_BUS_ADDRESS") {
        let uid = libc_uid();
        env_map.push((
            "DBUS_SESSION_BUS_ADDRESS".into(),
            format!("unix:path=/run/user/{uid}/bus"),
        ));
    }

    match Command::new("notify-send")
        .args([
            "--urgency",
            urgency,
            "--app-name",
            "checki",
            "--icon",
            "network-transmit-receive",
            title,
            body,
        ])
        .envs(env_map.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(status) if status.success() => {
            println!("\n{}", "[✓] Desktop notification sent.".green());
            true
        }
        Ok(status) => {
            eprintln!("\n{} notify-send exited with {}", "[!]".yellow(), status);
            false
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            eprintln!(
                "\n{} notify-send not found. Install it with:  {}",
                "[!]".yellow(),
                "sudo apt install libnotify-bin".bold()
            );
            false
        }
        Err(e) => {
            eprintln!("\n{} notify-send failed: {}", "[!]".yellow(), e);
            false
        }
    }
}

fn libc_uid() -> u32 {
    #[cfg(unix)]
    {
        libc_getuid()
    }
    #[cfg(not(unix))]
    {
        1000
    }
}

#[cfg(unix)]
fn libc_getuid() -> u32 {
    unsafe extern "C" {
        safe fn getuid() -> u32;
    }
    getuid()
}
