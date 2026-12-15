use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone)]
pub struct Config {
    pub root_path: PathBuf,
    pub target_dirs: HashSet<String>,
    pub protected_names: HashSet<String>,
    pub min_days: u64,
    pub force: bool,
    pub dry_run: bool,
}

impl Default for Config {
    fn default() -> Self {
        let target_dirs = HashSet::from([
            "target".to_string(),
            "node_modules".to_string(),
            ".venv".to_string(),
            "venv".to_string(),
            "dist".to_string(),
            "build".to_string(),
        ]);

        let protected_names = HashSet::from([
            ".git".to_string(),
            ".env".to_string(),
            ".env.local".to_string(),
        ]);

        Self {
            root_path: PathBuf::new(),
            target_dirs,
            protected_names,
            min_days: 30,
            force: false,
            dry_run: true,
        }
    }
}

impl Config {
    pub fn for_path(root_path: impl Into<PathBuf>) -> Self {
        Self {
            root_path: root_path.into(),
            ..Self::default()
        }
    }

    pub fn add_target_dirs<I>(&mut self, extra_targets: I)
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        for name in extra_targets {
            let trimmed = name.into().trim().to_string();
            if !trimmed.is_empty() {
                self.protected_names.insert(trimmed);
            }
        }
    }

    pub fn load_rules_file(&mut self, rules_path: &Path) -> io::Result<()> {
        if !rules_path.exists() {
            return Ok(());
        }

        let content = fs::read_to_string(rules_path)?;

        for raw_line in content.lines() {
            let line = raw_line.trim();

            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            if let Some(protected) = line.strip_prefix('!') {
                let name = protected.trim();
                if !name.is_empty() {
                    self.target_dirs.remove(name);
                    self.protected_names.insert(name.to_string());
                }
            } else {
                self.target_dirs.insert(line.to_string());
            }
        }

        Ok(())
    }
}
