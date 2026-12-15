use crate::{
    model::{CandidateDir, CleanError},
    policy::PolicyDecision,
};

#[derive(Debug, Clone, Default)]
pub struct CleanReport {
    pub candidates_found: usize,
    pub eligible_count: usize,
    pub cleaned_count: usize,
    pub reclaimable_bytes: u64,
    pub freed_bytes: u64,
    pub errors: Vec<CleanError>,
    pub outcomes: Vec<CandidateOutcome>,
}

#[derive(Debug, Clone)]
pub struct CandidateOutcome {
    pub candidate: CandidateDir,
    pub decision: PolicyDecision,
}

impl CleanReport {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_candidate(&mut self, _candidate: &CandidateDir) {
        self.candidates_found += 1;
    }

    pub fn record_eligible(&mut self, candidate: &CandidateDir) {
        self.eligible_count += 1;
        self.reclaimable_bytes = self.reclaimable_bytes.saturating_add(candidate.size_bytes);
    }

    pub fn record_cleaned(&mut self, freed_bytes: u64) {
        self.cleaned_count += 1;
        self.freed_bytes = self.freed_bytes.saturating_add(freed_bytes);
    }

    pub fn record_error(&mut self, error: CleanError) {
        self.errors.push(error);
    }

    pub fn record_outcome(&mut self, candidate: &CandidateDir, decision: PolicyDecision) {
        self.candidates_found += 1;
        match &decision {
            PolicyDecision::Clean => self.record_eligible(candidate),
            PolicyDecision::Skip(_) => {}
        }
        self.outcomes.push(CandidateOutcome {
            candidate: candidate.clone(),
            decision,
        });
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];

    if bytes < 1024 {
        return format!("{bytes} B");
    }

    let mut value = bytes as f64;
    let mut unit_idx = 0;

    while value >= 1024.0 && unit_idx < UNITS.len() - 1 {
        value /= 1024.0;
        unit_idx += 1;
    }

    format!("{value:.2} {}", UNITS[unit_idx])
}
