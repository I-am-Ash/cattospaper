use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FitMode {
    Cover,
    Contain,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PetMode {
    #[default]
    Off,
    Cat,
    Dog,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Monitor {
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub is_primary: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Assignment {
    pub video_path: Option<String>,
    pub fit: FitMode,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub running: bool,
    pub auto_paused_display: Option<String>,
    pub working_set_mb: Option<f64>,
    pub errors: HashMap<String, String>,
}

/// The single payload shape shared with the React UI (`src/types.ts`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub monitors: Vec<Monitor>,
    pub assignments: HashMap<String, Assignment>,
    pub paused: bool,
    pub startup_enabled: bool,
    pub pet_mode: PetMode,
    pub engine: EngineStatus,
    pub version: String,
}
