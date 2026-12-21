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
        /// New or empty destination directory for derived files.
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
            let bytes = std::fs::read(entry.path())?;
            let digest = blake3::hash(&bytes).to_hex().to_string();
            let text = String::from_utf8(bytes)?;
            if text.len() > max_bytes {
                anyhow::bail!("invalid chunk {name}");
            }
            let mut lines = text.lines();
            let header = lines
                .next()
                .ok_or_else(|| anyhow::anyhow!("empty chunk {name}"))?;
            let columns = lines
                .next()
                .ok_or_else(|| anyhow::anyhow!("chunk {name} is missing its column header"))?;
            if columns != "rsid\tchr\tpos\tgt" {
                anyhow::bail!("chunk {name} has an invalid column header");
            }
            let (header_filename, chromosome, start_position, end_position, snp_count) =
                genome_splitter::parse_header_line(header)?;
            if header_filename != name {
                anyhow::bail!("chunk {name} metadata names {header_filename}");
            }
            let parts: Vec<_> = lines.collect();
            let first = parts
                .first()
                .ok_or_else(|| anyhow::anyhow!("empty chunk {name}"))?;
            let last = parts.last().unwrap_or(first);
            let data_chromosome = first.split('\t').nth(1).unwrap_or("0").parse::<u8>()?;
            let data_start_position = first.split('\t').nth(2).unwrap_or("0").parse::<u64>()?;
            let data_end_position = last.split('\t').nth(2).unwrap_or("0").parse::<u64>()?;
            if chromosome.code() != data_chromosome
                || start_position != data_start_position
                || end_position != data_end_position
                || snp_count != parts.len()
            {
                anyhow::bail!("chunk {name} metadata does not match its data");
            }
            let part = name
                .strip_prefix(&format!("{}_p", chromosome.filename_label()))
                .and_then(|suffix| suffix.strip_suffix(".txt"))
                .and_then(|number| number.parse::<usize>().ok())
                .filter(|part| *part > 0)
                .ok_or_else(|| anyhow::anyhow!("invalid chunk filename {name}"))?;
            chunks.push((
                part,
                genome_splitter::ChunkInfo {
                    filename: name,
                    chromosome,
                    start_position,
                    end_position,
                    snp_count,
                    size_bytes: text.len(),
                    digest,
                },
            ));
        }
    }
    chunks.sort_unstable_by_key(|(part, chunk)| (chunk.chromosome, *part));
    let chunks: Vec<_> = chunks.into_iter().map(|(_, chunk)| chunk).collect();
    validate_written_chunks(output, &parsed.records, &chunks)?;
    println!("{}", style("VALIDATION PASS").green().bold());
    Ok(())
}
