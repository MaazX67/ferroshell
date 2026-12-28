use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppWindow {
    pub hwnd: isize,
    pub title: String,
    pub process: String,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskbarConfig {
    pub height: i32,
    pub position: TaskbarPosition,
    pub accent: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TaskbarPosition {
    Bottom,
    Top,
    Left,
    Right,
}

impl Default for TaskbarConfig {
    fn default() -> Self {
        Self {
            height: 48,
            position: TaskbarPosition::Bottom,
            accent: "#202020".to_string(),
        }
    }
}

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
