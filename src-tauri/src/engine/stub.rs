use super::EnginePlatform;
use crate::model::{Assignment, Monitor};
use std::collections::HashMap;
use std::time::Duration;

/// Non-Windows stand-in so the Rust crate compiles and runs on Linux for
/// development. The real wallpaper engine only exists on Windows.
pub struct Platform;

impl EnginePlatform for Platform {
    fn new() -> Self {
        Self
    }

    fn running(&self) -> bool {
        true
    }

    fn monitors(&mut self) -> Vec<Monitor> {
        vec![Monitor {
            id: "preview-display".into(),
            name: "Desktop Display".into(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            is_primary: true,
        }]
    }

    fn fullscreen(&self, _monitors: &[Monitor]) -> Option<String> {
        None
    }

    fn apply(
        &mut self,
        _monitors: &[Monitor],
        _assignments: &HashMap<String, Assignment>,
        _playing: bool,
        _covered: Option<&str>,
    ) -> HashMap<String, String> {
        HashMap::new()
    }

    fn pump(&mut self, wait: Duration) {
        std::thread::sleep(wait);
    }

    fn shutdown(&mut self) {}
}
