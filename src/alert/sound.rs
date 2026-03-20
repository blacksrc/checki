use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use colored::Colorize;

/// Generate a WAV file (in memory) containing a beep-pause pattern.
/// Returns the raw bytes of a valid WAV file.
fn generate_beep_wav(freq_hz: f32, tone_ms: u32, pause_ms: u32, cycles: u32) -> Vec<u8> {
    let sample_rate: u32 = 44100;
    let tone_samples = sample_rate * tone_ms / 1000;
    let pause_samples = sample_rate * pause_ms / 1000;
    let total_samples = (tone_samples + pause_samples) * cycles;
    let data_size = total_samples * 2; // 16-bit = 2 bytes per sample

    let mut wav = Vec::with_capacity(44 + data_size as usize);

    // WAV header
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_size).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes()); // chunk size
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // byte rate
    wav.extend_from_slice(&2u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_size.to_le_bytes());

    // Audio samples
    for cycle in 0..cycles {
        let _ = cycle;
        // Tone
        for i in 0..tone_samples {
            let t = i as f32 / sample_rate as f32;
            let sample = (t * freq_hz * 2.0 * std::f32::consts::PI).sin() * 0.4;
            let s16 = (sample * 32767.0) as i16;
            wav.extend_from_slice(&s16.to_le_bytes());
        }
        // Silence
        for _ in 0..pause_samples {
            wav.extend_from_slice(&0i16.to_le_bytes());
        }
    }

    wav
}

/// Find a working audio player command.
fn find_player() -> Option<&'static str> {
    for cmd in &["paplay", "aplay", "pw-play"] {
        if Command::new(cmd)
            .arg("--help")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok()
        {
            return Some(cmd);
        }
    }
    None
}

/// Spawn a looping beep in the background. Returns the child process.
fn spawn_player_loop(player: &str, wav_data: &[u8]) -> Option<Child> {
    // Write WAV to a temp file (players need seekable input)
    let tmp_path = std::env::temp_dir().join("checki-beep.wav");
    if let Ok(mut f) = std::fs::File::create(&tmp_path) {
        if f.write_all(wav_data).is_err() {
            return None;
        }
    } else {
        return None;
    }

    // Use a shell loop to repeat the sound
    let cmd = format!(
        "while true; do {} {} 2>/dev/null; done",
        player,
        tmp_path.display()
    );

    Command::new("sh")
        .args(["-c", &cmd])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

/// Spawn a repeating beep in the background (non-blocking for TUI mode).
/// Returns a stop flag and thread handle.
pub fn spawn_beep_thread() -> Option<(Arc<AtomicBool>, std::thread::JoinHandle<()>)> {
    let player = find_player()?;
    let wav = generate_beep_wav(800.0, 150, 100, 4); // 4 beeps per WAV (~1s)

    let stop = Arc::new(AtomicBool::new(false));
    let stop_clone = Arc::clone(&stop);

    let handle = std::thread::spawn(move || {
        let mut child = match spawn_player_loop(player, &wav) {
            Some(c) => c,
            None => return,
        };

        while !stop_clone.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(100));
        }

        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_file(std::env::temp_dir().join("checki-beep.wav"));
    });

    Some((stop, handle))
}

/// Play a repeating beep, blocking until `running` is set to false (CLI mode).
pub fn play_beep_blocking(running: &AtomicBool) {
    let player = match find_player() {
        Some(p) => p,
        None => {
            eprintln!(
                "{} No audio player found. Install one of: {}",
                "[!]".yellow(),
                "paplay, aplay, pw-play".bold()
            );
            return;
        }
    };

    let wav = generate_beep_wav(800.0, 150, 100, 4);
    let mut child = match spawn_player_loop(player, &wav) {
        Some(c) => c,
        None => {
            eprintln!("{} Failed to start audio player.", "[!]".yellow());
            return;
        }
    };

    println!(
        "{} Playing alert beep — press Ctrl+C to stop …",
        "[♪]".cyan()
    );

    while running.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(200));
    }

    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_file(std::env::temp_dir().join("checki-beep.wav"));
    println!("\n{}", "[♪] Stopped.".cyan());
}
