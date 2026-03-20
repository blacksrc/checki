use std::sync::{Arc, Mutex};

use crate::cli::Args;

#[derive(Clone, Debug)]
pub struct Settings {
    pub delay: f64,
    pub timeout: u64,
    pub count: u32,
    pub search: Option<String>,
    pub no_sound: bool,
    pub no_notify: bool,
    pub email: Option<String>,
}

pub type SharedSettings = Arc<Mutex<Settings>>;

impl Settings {
    pub fn from_args(args: &Args) -> Self {
        Self {
            delay: args.delay,
            timeout: args.timeout,
            count: args.count,
            search: args.search.clone(),
            no_sound: args.no_sound,
            no_notify: args.no_notify,
            email: args.email.clone(),
        }
    }
}

pub fn shared(args: &Args) -> SharedSettings {
    Arc::new(Mutex::new(Settings::from_args(args)))
}
