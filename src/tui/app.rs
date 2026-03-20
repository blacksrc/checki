use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

use crate::checker::{compute_stats, CheckResult, CheckUpdate, Stats};
use crate::settings::SharedSettings;

use super::settings::SettingsEditor;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Checking,
    Done,
}

pub struct App {
    pub url: String,
    pub results: Vec<CheckResult>,
    pub consecutive: u32,
    pub attempt: u32,
    pub phase: Phase,
    pub stats: Stats,
    pub alert_messages: Vec<String>,
    pub table_offset: usize,
    pub should_quit: bool,

    // Shared settings (readable by checker thread too)
    pub shared_settings: SharedSettings,

    // Settings panel
    pub show_settings: bool,
    pub settings_editor: SettingsEditor,

    // Sound
    beep_stop: Option<Arc<AtomicBool>>,
    beep_thread: Option<std::thread::JoinHandle<()>>,
    pub sound_playing: bool,
}

impl App {
    pub fn new(url: String, shared_settings: SharedSettings) -> Self {
        Self {
            url,
            results: Vec::new(),
            consecutive: 0,
            attempt: 0,
            phase: Phase::Checking,
            stats: Stats {
                min: 0.0,
                max: 0.0,
                avg: 0.0,
            },
            alert_messages: Vec::new(),
            table_offset: 0,
            should_quit: false,
            shared_settings,
            show_settings: false,
            settings_editor: SettingsEditor::new(),
            beep_stop: None,
            beep_thread: None,
            sound_playing: false,
        }
    }

    /// Drain all pending updates from the checker thread.
    pub fn drain_updates(&mut self, rx: &mpsc::Receiver<CheckUpdate>) {
        while let Ok(update) = rx.try_recv() {
            match update {
                CheckUpdate::Result {
                    result,
                    consecutive,
                    attempt,
                } => {
                    self.consecutive = consecutive;
                    self.attempt = attempt;
                    self.results.push(result);
                    self.stats = compute_stats(&self.results);
                    // Auto-scroll to bottom
                    let visible_rows = 10usize;
                    if self.results.len() > visible_rows {
                        self.table_offset = self.results.len() - visible_rows;
                    }
                }
                CheckUpdate::AlertStatus(msg) => {
                    self.alert_messages.push(msg);
                }
                CheckUpdate::Done => {
                    self.phase = Phase::Done;
                    self.trigger_sound();
                }
            }
        }
    }

    pub fn trigger_sound(&mut self) {
        let settings = self.shared_settings.lock().unwrap();
        if settings.no_sound {
            return;
        }
        drop(settings);

        if let Some((stop, handle)) = crate::alert::sound::spawn_beep_thread() {
            self.beep_stop = Some(stop);
            self.beep_thread = Some(handle);
            self.sound_playing = true;
            self.alert_messages
                .push("Playing alert — press [x] to stop".into());
        }
    }

    pub fn kill_sound(&mut self) {
        if let Some(ref stop) = self.beep_stop {
            stop.store(true, Ordering::Relaxed);
        }
        if let Some(handle) = self.beep_thread.take() {
            let _ = handle.join();
        }
        self.beep_stop = None;
        self.sound_playing = false;
    }

    pub fn scroll_up(&mut self) {
        self.table_offset = self.table_offset.saturating_sub(1);
    }

    pub fn scroll_down(&mut self) {
        let max = self.results.len().saturating_sub(1);
        if self.table_offset < max {
            self.table_offset += 1;
        }
    }

    pub fn passed_count(&self) -> usize {
        self.results.iter().filter(|r| r.success).count()
    }

    pub fn progress_ratio(&self) -> f64 {
        let count = self.shared_settings.lock().unwrap().count;
        if count == 0 {
            return 1.0;
        }
        (self.consecutive as f64 / count as f64).min(1.0)
    }

    pub fn target_count(&self) -> u32 {
        self.shared_settings.lock().unwrap().count
    }

    pub fn timeout_secs(&self) -> u64 {
        self.shared_settings.lock().unwrap().timeout
    }

    pub fn search_text(&self) -> Option<String> {
        self.shared_settings.lock().unwrap().search.clone()
    }

    pub fn open_settings(&mut self) {
        self.show_settings = true;
        self.settings_editor.error_msg = None;
    }

    pub fn close_settings(&mut self) {
        self.show_settings = false;
        self.settings_editor.editing = false;
        self.settings_editor.error_msg = None;
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.kill_sound();
    }
}
