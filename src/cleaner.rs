use std::{fs, path::Path, sync::mpsc};

use crate::{
    config::Config,
    model::{CandidateDir, CleanError},
    policy::{PolicyDecision, evaluated_policy},
    report::CleanReport,
    scanner::ScanEvent,
};

fn remove_candidate_dir(path: &Path) -> Result<(), CleanError> {
    let meta = fs::symlink_metadata(path).map_err(|e| {
        CleanError::new(
            path,
            format!("No se pudo leer metadata antes de borrar: {e}"),
        )
    })?;

    if meta.file_type().is_symlink() {
        return Err(CleanError::new(
            path,
            "Se omitió el borrado por ser un enlace simbólico o junction",
        ));
    }

    if !meta.is_dir() {
        return Err(CleanError::new(
            path,
            "La ruta candidata no corresponde a un directorio",
        ));
    }

    fs::remove_dir_all(path)
        .map_err(|e| CleanError::new(path, format!("Error al eliminar directorio: {e}")))?;

    Ok(())
}

pub fn process_scan_events(config: &Config, rx: mpsc::Receiver<ScanEvent>) -> CleanReport {
    let mut report = CleanReport::new();
    let mut approved: Vec<CandidateDir> = Vec::new();

    for event in rx {
        match event {
            ScanEvent::Error(err) => {
                report.record_error(err);
            }
            ScanEvent::Candidate(candidate) => {
                let decision = evaluated_policy(config, &candidate);
                report.record_outcome(&candidate, decision.clone());
                if matches!(decision, PolicyDecision::Clean) {
                    approved.push(candidate);
                }
            }
        }
    }

    if !config.dry_run {
        for candidate in approved {
            match remove_candidate_dir(&candidate.path) {
                Ok(()) => {
                    report.record_cleaned(candidate.size_bytes);
                }
                Err(err) => {
                    report.record_error(err);
                }
            }
        }
    }

    report
}
