use crate::{config::Config, report::CleanReport};

pub mod cleaner;
pub mod config;
pub mod model;
pub mod policy;
pub mod report;
pub mod scanner;

pub fn run_cleaner(config: &Config) -> CleanReport {
    let rx = scanner::scan_candidates(config);
    cleaner::process_scan_events(config, rx)
}
