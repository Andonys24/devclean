use std::path::PathBuf;

// Type of candidate folder detected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CandidateKind {
    CargoTarget,
    NodeModules,
    PythonVenv,
    BuildOutput,
    Custom(String),
}

impl CandidateKind {
    pub fn from_dir_name(name: &str) -> Self {
        match name {
            "target" => Self::CargoTarget,
            "node_modules" => Self::NodeModules,
            ".venv" | "venv" => Self::PythonVenv,
            "dist" | "build" => Self::BuildOutput,
            other => Self::Custom(other.to_string()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct CandidateDir {
    pub path: PathBuf,
    pub kind: CandidateKind,
    pub size_bytes: u64,
    pub age_days: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct CleanError {
    pub path: PathBuf,
    pub message: String,
}

impl CleanError {
    pub fn new(path: impl Into<PathBuf>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}
