// winview-app/src/main.rs

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;
use winview_app::cli;
use winview_app::logging;

#[derive(Parser)]
#[command(
    name = "winview-app",
    version,
    about = "WinDiff - Windows Registry Snapshot Comparison Utility"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Inspect and display Explorer configuration as a human-readable table
    Inspect,
    /// Output full inspection snapshot as JSON
    Dump {
        /// Output format (json)
        #[arg(long, default_value = "json")]
        format: String,
    },
    /// Export inspection snapshot as TOML (lossy, for debugging)
    Export,
    /// Compare two registry inspection JSON snapshots
    Compare {
        /// Path to the "before" snapshot JSON file
        before: PathBuf,
        /// Path to the "after" snapshot JSON file
        after: PathBuf,
        /// Output format (text or json)
        #[arg(long, default_value = "text")]
        format: String,
    },
    /// Capture the read-only Explorer preset snapshot to a WinDiff snapshot file
    Capture {
        /// Output file path for the captured snapshot (never overwritten)
        output: PathBuf,
    },
    /// Capture a scoped HKCU/HKLM subtree to a WinDiff snapshot file
    CaptureScope {
        /// Registry root: HKCU or HKLM
        root: String,
        /// Key path within the root
        path: String,
        /// Output file path (never overwritten)
        output: PathBuf,
    },
    /// Launch the read-only desktop inspector
    #[cfg(feature = "gui")]
    Gui,
}

fn main() -> Result<ExitCode> {
    logging::init_logging();

    let cli = Cli::parse();

    match cli.command {
        Commands::Inspect => cli::inspect::run_inspect(),

        Commands::Dump { format } => {
            if format == "json" {
                cli::inspect::run_dump_json()
            } else {
                eprintln!("Unsupported format: {}", format);

                Ok(ExitCode::from(2))
            }
        }

        Commands::Export => cli::output::run_export_toml(),

        Commands::Compare {
            before,
            after,
            format,
        } => cli::compare::run_compare(&before, &after, &format),

        Commands::Capture { output } => cli::capture::run_capture(&output),

        Commands::CaptureScope { root, path, output } => cli::capture_scope::run_capture_scope(
            &root,
            &path,
            winview_core::RegistryView::default(),
            &output,
        ),

        #[cfg(feature = "gui")]
        Commands::Gui => {
            winview_app::gui::run_gui()?;

            Ok(ExitCode::SUCCESS)
        }
    }
}
