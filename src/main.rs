use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::{Parser, Subcommand};
use console::style;
use genome_splitter::{
    DEFAULT_MAX_CHUNK_BYTES, RunOptions, run, validate_output_dir,
};
use indicatif::{ProgressBar, ProgressStyle};

#[derive(Debug, Parser)]
@
#[command(
    name = "genome-splitter",
    version,
    about = "Deterministic, privacy-conscious genome chunking and SNP extraction",
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Parse a raw file, write web-readable chunks, panel extracts, and reports.
    Run {
        /// Input AncestryDNA-style tab-delimited file.
        input: PathBuf,
        /// Destination directory for derived files.
        output: PathBuf,
        /// Maximum byte size for every chunk file.
        #[arg(long, default_value_t = DEFAULT_MAX_CHUNK_BYTES)]
        max_bytes: usize,
        /// Skip trait and clinical/PGx extracts.
        #[arg(long)]
        no_extract: bool,
        /// Emit machine-readable summary JSON.
        #[arg(long)]
        json: bool,
    },
    /// Validate an existing output directory against a raw input file.
    Validate {
        input: PathBuf,
        output: PathBuf,
        #[arg(long, default_value_t = DEFAULT_MAX_CHUNK_BYTES)]
        max_bytes: usize,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Run {
            input,
            output,
            max_bytes,
            no_extract,
            json,
        } => run_command(input, output, max_bytes, no_extract, json),
        Command::Validate {
            input,
            output,
            max_bytes,
        } => validate_command(&input, &output, max_bytes),
    }
}

fn run_command(
    input: PathBuf,
    output: PathBuf,
    max_bytes: usize,
    no_extract: bool,
    json: bool,
) -> Result<()> {
    let progress = if json {
        ProgressBar::hidden()
    } else {
        let pb = ProgressBar::new_spinner();
        pb.set_style(
            ProgressStyle::with_template("{spinner:.cyan} {msg}")?.tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏ "),
        );
        pb.enable_steady_tick(std::time::Duration::from_millis(90));
        pb.set_message("Parsing and sorting records…");
        pb
    };
    let summary = run(&RunOptions {
        input,
        output_dir: output,
        max_chunk_bytes: max_bytes,
        write_extracts: !no_extract,
    })?;
    progress.finish_and_clear();
    if json {
        println!("{}", serde_json::to_string(&summary)?);
    } else {
        println!(
            "{}",
            style("GENOME SPLITTER / DETERMINISTIC RUN").cyan().bold()
        );
        println!("  ✓ {} records preserved", summary.total_rows);
        println!("  ✓ {} chunks written", summary.chunk_count);
        println!("  ✓ largest chunk: {} bytes", summary.max_chunk_bytes);
        println!("  ✓ digest: {}", summary.raw_digest);
        println!("  ✓ manifest: genome_manifest.json");
        println!("  ✓ integrity: zero dropped or writer-duplicated rows");
    }
    Ok(())
}

fn validate_command(input: &Path, output: &Path, max_bytes: usize) -> Result<()> {
    validate_output_dir(input, output, max_bytes)?;
    println!("{}", style("GENOME SPLITTER / VALIDATION SUCCESS").green().bold());
    println!("  ✓ all chunks match raw input records and checksums");
    Ok(())
}
