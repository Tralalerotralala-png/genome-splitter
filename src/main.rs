use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::{Parser, Subcommand};
use console::style;
use genome_splitter::{
    DEFAULT_MAX_CHUNK_BYTES, RunOptions, parse_raw_file, run, validate_written_chunks,
};
use indicatif::{ProgressBar, ProgressStyle};

#[derive(Debug, Parser)]
#[command(
    name = "genome-splitter",
    version,
    about = "Deterministic, privacy-conscious genome chunking and SNP extraction"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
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
    match cli.command.unwrap_or(Command::Run {
        input: PathBuf::from("AncestryDNA_raw.txt"),
        output: PathBuf::from("genome-derived"),
        max_bytes: DEFAULT_MAX_CHUNK_BYTES,
        no_extract: false,
        json: false,
    }) {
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
    let progress = ProgressBar::new_spinner();
    progress.set_style(
        ProgressStyle::with_template("{spinner:.cyan} {msg}")?.tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏ "),
    );
    progress.enable_steady_tick(std::time::Duration::from_millis(90));
    progress.set_message("Parsing and sorting records…");
    let summary = run(&RunOptions {
        input,
        output_dir: output,
        max_chunk_bytes: max_bytes,
        write_extracts: !no_extract,
    })?;
    progress.finish_and_clear();
    if json {
        println!(
            "{{\"input\":\"{}\",\"rows\":{},\"chunks\":{},\"max_chunk_bytes\":{},\"digest\":\"{}\"}}",
            summary.input_name,
            summary.total_rows,
            summary.chunk_count,
            summary.max_chunk_bytes,
            summary.raw_digest
        );
    } else {
        println!(
            "{}",
            style("GENOME SPLITTER / DETERMINISTIC RUN").cyan().bold()
        );
        println!("  ✓ {} records preserved", summary.total_rows);
        println!("  ✓ {} chunks written", summary.chunk_count);
        println!("  ✓ largest chunk: {} bytes", summary.max_chunk_bytes);
        println!("  ✓ digest: {}", summary.raw_digest);
        println!("  ✓ integrity: zero dropped or writer-duplicated rows");
    }
    Ok(())
}

fn validate_command(input: &Path, output: &Path, max_bytes: usize) -> Result<()> {
    let parsed = parse_raw_file(input)?;
    let mut chunks = Vec::new();
    for entry in std::fs::read_dir(output)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("chr")
            && Path::new(&name)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("txt"))
        {
            let text = std::fs::read_to_string(entry.path())?;
            let fields: Vec<_> = text.lines().take(1).collect();
            if fields.is_empty() || text.len() > max_bytes {
                anyhow::bail!("invalid chunk {name}");
            }
            let _ = fields;
            let parts: Vec<_> = text.lines().skip(2).collect();
            let first = parts
                .first()
                .ok_or_else(|| anyhow::anyhow!("empty chunk {name}"))?;
            let last = parts.last().unwrap_or(first);
            let chromosome = first.split('\t').nth(1).unwrap_or("0").parse::<u8>()?;
            let start_position = first.split('\t').nth(2).unwrap_or("0").parse::<u64>()?;
            let end_position = last.split('\t').nth(2).unwrap_or("0").parse::<u64>()?;
            chunks.push(genome_splitter::ChunkInfo {
                filename: name,
                chromosome: genome_splitter::Chromosome::from_code(chromosome)?,
                start_position,
                end_position,
                snp_count: parts.len(),
                size_bytes: text.len(),
            });
        }
    }
    chunks.sort_by(|left, right| left.filename.cmp(&right.filename));
    validate_written_chunks(output, &parsed.records, &chunks)?;
    println!("{}", style("VALIDATION PASS").green().bold());
    Ok(())
}
