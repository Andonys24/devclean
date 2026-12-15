use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, mpsc},
    time::{Duration, SystemTime},
};

use rayon::iter::{IntoParallelIterator, ParallelIterator};
use walkdir::{DirEntry, WalkDir};

use crate::{
    config::Config,
    model::{CandidateDir, CandidateKind, CleanError},
};

#[derive(Debug, Clone)]
pub enum ScanEvent {
    Candidate(CandidateDir),
    Error(CleanError),
}

pub fn scan_candidates(config: &Config) -> mpsc::Receiver<ScanEvent> {
    let (tx, rx) = mpsc::channel::<ScanEvent>();

    let raw_candidates: Vec<(PathBuf, String)> = collect_raw_candidates(config, &tx);

    let now = SystemTime::now();
    let age_cache: Mutex<HashMap<PathBuf, Option<u64>>> = Mutex::new(HashMap::new());

    raw_candidates
        .into_par_iter()
        .for_each_with(tx, |sender, (path, dir_name)| {
            let kind = CandidateKind::from_dir_name(&dir_name);
            let size_bytes = measure_dir_size(&path, sender);
            let project_root = path.parent().unwrap_or(&path).to_path_buf();

            let age_days = get_or_measure_age_days(&age_cache, &project_root, config, now, sender);

            let candidate = CandidateDir {
                path,
                kind,
                size_bytes,
                age_days,
            };

            let _ = sender.send(ScanEvent::Candidate(candidate));
        });

    rx
}

fn collect_raw_candidates(
    config: &Config,
    sender: &mpsc::Sender<ScanEvent>,
) -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();

    if !config.root_path.exists() {
        let _ = sender.send(ScanEvent::Error(CleanError::new(
            &config.root_path,
            "La ruta raiz no existe",
        )));
        return found;
    }

    let mut walker = WalkDir::new(&config.root_path)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| {
            if entry.depth() == 0 {
                return true;
            }
            if let Some(name) = entry.file_name().to_str()
                && config.protected_names.contains(name)
            {
                return false;
            }
            true
        });

    while let Some(entry_res) = walker.next() {
        match entry_res {
            Ok(entry) => {
                if entry.depth() > 0 && entry.file_type().is_dir() {
                    let matched_name = entry
                        .file_name()
                        .to_str()
                        .filter(|name| config.target_dirs.contains(*name))
                        .map(str::to_string);

                    if let Some(name) = matched_name {
                        found.push((entry.into_path(), name));
                        walker.skip_current_dir();
                    }
                }
            }
            Err(err) => {
                let path = err
                    .path()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| config.root_path.clone());
                let _ = sender.send(ScanEvent::Error(CleanError::new(
                    path,
                    format!("Error al recorrer directorio: {err}"),
                )));
            }
        }
    }

    found
}

fn measure_dir_size(dir: &Path, sender: &mpsc::Sender<ScanEvent>) -> u64 {
    let mut total_bytes: u64 = 0;

    for entry_res in WalkDir::new(dir).follow_links(false) {
        match entry_res {
            Ok(entry) => {
                if entry.file_type().is_file() {
                    match entry.metadata() {
                        Ok(meta) => {
                            total_bytes = total_bytes.saturating_add(meta.len());
                        }
                        Err(err) => {
                            let _ = sender.send(ScanEvent::Error(CleanError::new(
                                entry.path(),
                                format!("No se pudo leer la metadata del archivo: {err}"),
                            )));
                        }
                    }
                }
            }
            Err(err) => {
                let path = err
                    .path()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| dir.to_path_buf());
                let _ = sender.send(ScanEvent::Error(CleanError::new(
                    path,
                    format!("Error midiendo el tamano: {err}"),
                )));
            }
        }
    }
    total_bytes
}

fn should_visit_for_age(entry: &DirEntry, config: &Config) -> bool {
    if entry.depth() == 0 {
        return true;
    }

    match entry.file_name().to_str() {
        Some(name) => !config.protected_names.contains(name) && !config.target_dirs.contains(name),
        None => true,
    }
}

fn measure_project_age_days(
    project_dir: &Path,
    config: &Config,
    now: SystemTime,
    sender: &mpsc::Sender<ScanEvent>,
) -> Option<u64> {
    let mut latest_modified: Option<SystemTime> = None;
    let walker = WalkDir::new(project_dir)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| should_visit_for_age(entry, config));

    for entry_res in walker {
        match entry_res {
            Ok(entry) => {
                if entry.file_type().is_file()
                    && let Ok(meta) = entry.metadata()
                    && let Ok(modified) = meta.modified()
                {
                    latest_modified = latest_modified.max(Some(modified));
                }
            }
            Err(err) => {
                if let Some(path) = err.path() {
                    let _ = sender.send(ScanEvent::Error(CleanError::new(
                        path,
                        format!("Error leyendo actividad del proyecto: {err}"),
                    )));
                }
            }
        }
    }

    let reference_time = latest_modified.or_else(|| {
        fs::metadata(project_dir)
            .ok()
            .and_then(|m| m.modified().ok())
    })?;

    let elapsed: Duration = now.duration_since(reference_time).ok()?;
    Some(elapsed.as_secs() / 86_400)
}

fn get_or_measure_age_days(
    cache: &Mutex<HashMap<PathBuf, Option<u64>>>,
    project_root: &Path,
    config: &Config,
    now: SystemTime,
    sender: &mpsc::Sender<ScanEvent>,
) -> Option<u64> {
    if let Ok(guard) = cache.lock()
        && let Some(cached) = guard.get(project_root)
    {
        return *cached;
    }

    let computed = measure_project_age_days(project_root, config, now, sender);

    if let Ok(mut guard) = cache.lock() {
        guard.entry(project_root.to_path_buf()).or_insert(computed);
    }

    computed
}
