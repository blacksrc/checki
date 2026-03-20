use crossterm::event::{KeyCode, KeyEvent};

use crate::settings::SharedSettings;

pub const FIELD_COUNT: usize = 7;

pub const FIELD_LABELS: [&str; FIELD_COUNT] = [
    "Delay (s)",
    "Timeout (s)",
    "Count",
    "Search text",
    "Sound",
    "Notify",
    "Email",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Float,
    Uint,
    Toggle,
    OptText,
}

pub const FIELD_KINDS: [FieldKind; FIELD_COUNT] = [
    FieldKind::Float,   // delay
    FieldKind::Uint,    // timeout
    FieldKind::Uint,    // count
    FieldKind::OptText, // search
    FieldKind::Toggle,  // no_sound (inverted: "Sound: ON/OFF")
    FieldKind::Toggle,  // no_notify
    FieldKind::OptText, // email
];

pub struct SettingsEditor {
    pub focused: usize,
    pub editing: bool,
    pub edit_buffer: String,
    pub error_msg: Option<String>,
}

impl SettingsEditor {
    pub fn new() -> Self {
        Self {
            focused: 0,
            editing: false,
            edit_buffer: String::new(),
            error_msg: None,
        }
    }

    pub fn move_up(&mut self) {
        if self.focused > 0 {
            self.focused -= 1;
        }
        self.error_msg = None;
    }

    pub fn move_down(&mut self) {
        if self.focused < FIELD_COUNT - 1 {
            self.focused += 1;
        }
        self.error_msg = None;
    }

    /// Get the display value for a field from current settings.
    pub fn field_value(&self, idx: usize, shared: &SharedSettings) -> String {
        let s = shared.lock().unwrap();
        match idx {
            0 => format!("{:.1}", s.delay),
            1 => s.timeout.to_string(),
            2 => s.count.to_string(),
            3 => s.search.clone().unwrap_or_default(),
            4 => if s.no_sound { "OFF" } else { "ON" }.into(),
            5 => if s.no_notify { "OFF" } else { "ON" }.into(),
            6 => s.email.clone().unwrap_or_default(),
            _ => String::new(),
        }
    }

    pub fn start_edit(&mut self, shared: &SharedSettings) {
        let kind = FIELD_KINDS[self.focused];
        match kind {
            FieldKind::Toggle => {
                // Toggle immediately, no edit mode
                self.toggle(shared);
            }
            _ => {
                self.edit_buffer = self.field_value(self.focused, shared);
                self.editing = true;
                self.error_msg = None;
            }
        }
    }

    fn toggle(&mut self, shared: &SharedSettings) {
        let mut s = shared.lock().unwrap();
        match self.focused {
            4 => s.no_sound = !s.no_sound,
            5 => s.no_notify = !s.no_notify,
            _ => {}
        }
    }

    pub fn commit_edit(&mut self, shared: &SharedSettings) {
        let buf = self.edit_buffer.trim().to_string();

        let result: Result<(), String> = match self.focused {
            0 => buf
                .parse::<f64>()
                .map(|v| {
                    shared.lock().unwrap().delay = v.max(0.1);
                })
                .map_err(|_| "Invalid number".into()),
            1 => buf
                .parse::<u64>()
                .map(|v| {
                    shared.lock().unwrap().timeout = v.max(1);
                })
                .map_err(|_| "Invalid integer".into()),
            2 => buf
                .parse::<u32>()
                .map(|v| {
                    shared.lock().unwrap().count = v.max(1);
                })
                .map_err(|_| "Invalid integer".into()),
            3 => {
                shared.lock().unwrap().search = if buf.is_empty() { None } else { Some(buf) };
                Ok(())
            }
            6 => {
                shared.lock().unwrap().email = if buf.is_empty() { None } else { Some(buf) };
                Ok(())
            }
            _ => Ok(()),
        };

        match result {
            Ok(()) => {
                self.editing = false;
                self.error_msg = None;
            }
            Err(msg) => {
                self.error_msg = Some(msg);
            }
        }
    }

    pub fn cancel_edit(&mut self) {
        self.editing = false;
        self.edit_buffer.clear();
        self.error_msg = None;
    }

    pub fn handle_key(&mut self, key: KeyEvent, shared: &SharedSettings) -> bool {
        // Returns true if the settings panel should close
        if self.editing {
            match key.code {
                KeyCode::Enter => self.commit_edit(shared),
                KeyCode::Esc => self.cancel_edit(),
                KeyCode::Backspace => {
                    self.edit_buffer.pop();
                }
                KeyCode::Char(c) => {
                    self.edit_buffer.push(c);
                    self.error_msg = None;
                }
                _ => {}
            }
            false
        } else {
            match key.code {
                KeyCode::Char('s') | KeyCode::Esc => true, // close
                KeyCode::Up | KeyCode::Char('k') => {
                    self.move_up();
                    false
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.move_down();
                    false
                }
                KeyCode::Enter | KeyCode::Char(' ') => {
                    self.start_edit(shared);
                    false
                }
                _ => false,
            }
        }
    }
}
