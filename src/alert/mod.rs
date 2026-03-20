pub mod email;
pub mod log;
pub mod notify;
pub mod sound;

/// Build an env var list with DISPLAY defaulting to ":0".
pub fn env_with_display() -> Vec<(String, String)> {
    let mut env_map: Vec<(String, String)> = std::env::vars().collect();
    if !env_map.iter().any(|(k, _)| k == "DISPLAY") {
        env_map.push(("DISPLAY".into(), ":0".into()));
    }
    env_map
}
