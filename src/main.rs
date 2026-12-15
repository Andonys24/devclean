use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;

use devclean::config::Config;
use devclean::policy::PolicyDecision;
use devclean::report::{CleanReport, format_bytes};
use devclean::run_cleaner;

/// Limpiador inteligente de carpetas pesadas de desarrollo (target, node_modules, .venv, dist, build).
#[derive(Parser, Debug)]
#[command(name = "devclean", version, about)]
struct Cli {
    /// Ruta raíz a escanear (ej. C:\Dev\src).
    #[arg(long)]
    path: PathBuf,

    /// Antiguedad minima en días para considerar una carpeta candidata como elegible.
    #[arg(long, default_value_t = 30)]
    min_days: u64,

    /// Omite la restricción de antiguedad mínima (`--min-days`) y edad desconocida.
    #[arg(long, default_value_t = false)]
    force: bool,

    /// Simula la limpieza y muestra el reporte sin borrar nada en disco.
    #[arg(long, default_value_t = false)]
    dry_run: bool,

    /// Omite la confirmacion interactiva al borrar en modo real.
    #[arg(short = 'y', long, default_value_t = false)]
    yes: bool,

    /// Ruta opcional a un archivo de reglas extra (una carpeta por línea; `!` protege el nombre).
    #[arg(long)]
    config: Option<PathBuf>,

    /// Imprime carpeta y su estado cuando se activa.
    #[arg(short, long, default_value_t = false)]
    verbose: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let mut cfg = Config::for_path(&cli.path);
    cfg.min_days = cli.min_days;
    cfg.force = cli.force;
    cfg.dry_run = cli.dry_run;

    if let Some(rules_path) = &cli.config
        && let Err(err) = cfg.load_rules_file(rules_path)
    {
        eprintln!(
            "Error al cargar el archivo de configuración '{}': {err}",
            rules_path.display()
        );
        return ExitCode::FAILURE;
    }

    let report = if cfg.dry_run || cli.yes {
        run_cleaner(&cfg)
    } else {
        let mut preview_cfg = cfg.clone();
        preview_cfg.dry_run = true;
        let preview = run_cleaner(&preview_cfg);

        if preview.eligible_count == 0 {
            preview
        } else if confirm_deletion(&preview) {
            run_cleaner(&cfg)
        } else {
            println!("Limpieza cancelada por el usuario.");
            return ExitCode::SUCCESS;
        }
    };

    print_report(&report, cfg.dry_run, cli.verbose);

    if report.errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn confirm_deletion(preview: &CleanReport) -> bool {
    print!(
        "Se eliminarán {} carpetas ({}). ¿Continuar? [y/N]: ",
        preview.eligible_count,
        format_bytes(preview.reclaimable_bytes)
    );
    if io::stdout().flush().is_err() {
        return false;
    }

    let mut input = String::new();
    if io::stdin().read_line(&mut input).is_err() {
        return false;
    }

    matches!(input.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

fn print_report(report: &CleanReport, dry_run: bool, verbose: bool) {
    let mode_label = if dry_run {
        "SIMULACIÓN (--dry-run)"
    } else {
        "EJECUCIÓN REAL"
    };

    println!("=== Resumen de limpieza [{mode_label}] ===");
    println!("Candidatas detectadas : {}", report.candidates_found);
    println!("Carpetas elegibles     : {}", report.eligible_count);
    println!("Carpetas eliminadas    : {}", report.cleaned_count);
    println!(
        "Espacio recuperable    : {}",
        format_bytes(report.reclaimable_bytes)
    );
    println!(
        "Espacio liberado       : {}",
        format_bytes(report.freed_bytes)
    );

    if verbose && !report.outcomes.is_empty() {
        println!("\n--- Detalle de candidatas ---");
        for item in &report.outcomes {
            let age_label = item
                .candidate
                .age_days
                .map(|d| format!("{d}d"))
                .unwrap_or_else(|| "desconocida".to_string());
            let status = match &item.decision {
                PolicyDecision::Clean => "ELEGIBLE".to_string(),
                PolicyDecision::Skip(reason) => format!("OMITIDA ({reason})"),
            };
            println!(
                "  [{}] {} ({}, edad: {age_label})",
                status,
                item.candidate.path.display(),
                format_bytes(item.candidate.size_bytes)
            );
        }
    }

    if !report.errors.is_empty() {
        eprintln!("\nErrores ocurridos ({}):", report.errors.len());
        for err in &report.errors {
            eprintln!("  - [{}] {}", err.path.display(), err.message);
        }
    }
}
