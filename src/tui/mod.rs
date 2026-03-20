pub mod app;
pub mod event;
pub mod settings;
pub mod ui;

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use crossterm::event::{KeyCode, KeyModifiers};
use crossterm::terminal::{self, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::execute;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::checker::{self, CheckUpdate};
use crate::settings::SharedSettings;
use app::App;

pub fn run_tui(
    url: String,
    shared_settings: SharedSettings,
    log_path: Option<std::path::PathBuf>,
    running: Arc<AtomicBool>,
) -> io::Result<()> {
    let (tx, rx) = mpsc::channel::<CheckUpdate>();

    // Spawn checker thread with shared settings
    let check_url = url.clone();
    let check_settings = Arc::clone(&shared_settings);
    let check_running = Arc::clone(&running);
    let alert_tx = tx.clone();

    // Read alert config for the background thread
    let thread_settings = Arc::clone(&shared_settings);

    std::thread::spawn(move || {
        checker::run_checks_shared(&check_url, &check_settings, &check_running, &tx);

        // Fire non-sound alerts from background
        let s = thread_settings.lock().unwrap();
        let no_notify = s.no_notify;
        let email = s.email.clone();
        drop(s);

        if !no_notify {
            let ok = crate::alert::notify::send_notification(
                "Website HEALTHY ✓",
                &format!("{} is up!", check_url),
                "normal",
            );
            let msg = if ok {
                "Desktop notification sent"
            } else {
                "Desktop notification failed"
            };
            let _ = alert_tx.send(CheckUpdate::AlertStatus(msg.into()));
        }

        if let Some(ref recipient) = email {
            let sender_email = std::env::var("SENDER_EMAIL").unwrap_or_default();
            let sender_password = std::env::var("SENDER_PASSWORD").unwrap_or_default();
            if !sender_email.is_empty() && !sender_password.is_empty() {
                let msg = match crate::alert::email::send_email(
                    recipient,
                    &format!("Website HEALTHY: {}", check_url),
                    &format!("{} is up!", check_url),
                    &sender_email,
                    &sender_password,
                ) {
                    Ok(()) => "Email sent",
                    Err(_) => "Email failed",
                };
                let _ = alert_tx.send(CheckUpdate::AlertStatus(msg.into()));
            } else {
                let _ = alert_tx.send(CheckUpdate::AlertStatus(
                    "Email skipped: SENDER_EMAIL/SENDER_PASSWORD not set".into(),
                ));
            }
        }
    });

    // Setup terminal
    terminal::enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new(url, shared_settings);
    let tick_rate = Duration::from_millis(100);

    // Main loop
    loop {
        app.drain_updates(&rx);

        terminal.draw(|frame| ui::draw(frame, &app))?;

        if app.should_quit || !running.load(Ordering::Relaxed) {
            break;
        }

        match event::poll_event(tick_rate)? {
            event::AppEvent::Key(key) => {
                if app.show_settings {
                    let should_close =
                        app.settings_editor.handle_key(key, &app.shared_settings);
                    if should_close {
                        app.close_settings();
                    }
                } else {
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => {
                            app.kill_sound();
                            app.should_quit = true;
                        }
                        KeyCode::Char('c')
                            if key.modifiers.contains(KeyModifiers::CONTROL) =>
                        {
                            app.kill_sound();
                            running.store(false, Ordering::Relaxed);
                            app.should_quit = true;
                        }
                        KeyCode::Char('s') => app.open_settings(),
                        KeyCode::Char('x') => {
                            if app.sound_playing {
                                app.kill_sound();
                                app.alert_messages.push("Sound stopped.".into());
                            }
                        }
                        KeyCode::Up | KeyCode::Char('k') => app.scroll_up(),
                        KeyCode::Down | KeyCode::Char('j') => app.scroll_down(),
                        _ => {}
                    }
                }
            }
            event::AppEvent::Tick => {}
        }
    }

    // Restore terminal
    terminal::disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;

    // Log results if requested
    if let Some(ref log_path) = log_path {
        crate::alert::log::append_log(log_path, &app.url, &app.results);
    }

    Ok(())
}
