use std::fmt;

use crate::{config::Config, model::CandidateDir};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkipReason {
    Protected,
    TooRecent { age_days: u64, min_days: u64 },
    UnknownAge,
}

impl fmt::Display for SkipReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SkipReason::Protected => {
                write!(f, "proyecto protegido")
            }
            SkipReason::TooRecent { age_days, min_days } => {
                write!(
                    f,
                    "actividad reciente ({age_days} días < mínimo {min_days} días)"
                )
            }
            SkipReason::UnknownAge => {
                write!(f, "no se pudo determinar la antigüedad del proyecto")
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyDecision {
    Clean,
    Skip(SkipReason),
}

fn is_protected(config: &Config, candidate: &CandidateDir) -> bool {
    if let Some(name) = candidate.path.file_name().and_then(|n| n.to_str())
        && config.protected_names.contains(name)
    {
        return true;
    }

    candidate
        .path
        .components()
        .filter_map(|c| c.as_os_str().to_str())
        .any(|part| config.protected_names.contains(part))
}

pub fn evaluated_policy(config: &Config, candidate: &CandidateDir) -> PolicyDecision {
    if is_protected(config, candidate) {
        return PolicyDecision::Skip(SkipReason::Protected);
    }

    if config.force {
        return PolicyDecision::Clean;
    }

    match candidate.age_days {
        Some(age_days) if age_days >= config.min_days => PolicyDecision::Clean,
        Some(age_days) => PolicyDecision::Skip(SkipReason::TooRecent {
            age_days,
            min_days: config.min_days,
        }),
        None => PolicyDecision::Skip(SkipReason::UnknownAge),
    }
}
