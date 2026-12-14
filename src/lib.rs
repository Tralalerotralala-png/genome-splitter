//! Privacy-conscious parsing, deterministic chunking, and panel extraction.
//!
//! The crate never embeds a user's raw genome. It accepts a path at runtime,
//! writes only derived outputs, and keeps source paths out of generated reports.

mod chunk;
mod extract;
mod model;
mod parser;
mod report;

pub use chunk::{ChunkInfo, ChunkOptions, parse_header_line, write_chunks};
pub use extract::{ExtractionSummary, write_panel_extracts};
pub use model::{Chromosome, SnpRecord};
pub use parser::{ParseResult, parse_raw_file};
pub use report::write_summary_report;

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use thiserror::Error;

pub const DEFAULT_MAX_CHUNK_BYTES: usize = 350 * 1024;

#[derive(Debug, Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid raw genome input: {0}")]
    InvalidInput(String),
    #[error("output validation failed: {0}")]
    Validation(String),
}

#[derive(Debug, Clone)]
pub struct RunOptions {
    pub input: PathBuf,
    pub output_dir: PathBuf,
    pub max_chunk_bytes: usize,
    pub write_extracts: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunSummary {
    pub input_name: String,
    pub total_rows: usize,
    pub chunk_count: usize,
    pub max_chunk_bytes: usize,
    pub raw_digest: String,
    pub extraction: Option<ExtractionSummary>,
}

#[derive(Debug, Serialize)]
struct IntegrityManifest<'a> {
    schema_version: u8,
    generator: &'static str,
    input_filename: &'a str,
    total_rows: usize,
    max_chunk_bytes: usize,
    raw_digest: &'a str,
    chunks: &'a [ChunkInfo],
    extraction: Option<&'a ExtractionSummary>,
}

/// Parse the input and produce every deterministic derived artifact.
///
/// # Errors
///
/// Returns an error when parsing, writing, or post-write validation fails.
pub fn run(options: &RunOptions) -> Result<RunSummary, Error> {
    if options.max_chunk_bytes < 64 {
        return Err(Error::InvalidInput(
            "max chunk size must be at least 64 bytes".to_owned(),
        ));
    }
    fs::create_dir_all(&options.output_dir)?;
    if options.output_dir.exists() {
        for entry in fs::read_dir(&options.output_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    if name.starts_with("chr") && name.ends_with(".txt") {
                        let _ = fs::remove_file(path);
                    }
                }
            }
        }
    }

    let parsed = parse_raw_file(&options.input)?;
    let chunk_options = ChunkOptions {
        max_bytes: options.max_chunk_bytes,
    };
    let chunks = write_chunks(&options.output_dir, &parsed.records, &chunk_options)?;
    let extraction = if options.write_extracts {
        Some(write_panel_extracts(&options.output_dir, &parsed.records)?)
    } else {
        None
    };
    let raw_digest = digest_records(&parsed.records);
    validate_written_chunks(&options.output_dir, &parsed.records, &chunks)?;

    write_summary_report(
        &options.output_dir,
        &options.input,
        &parsed,
        &chunks,
        extraction.as_ref(),
    )?;

    let summary = RunSummary {
        input_name: options
            .input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("input.txt")
            .to_owned(),
        total_rows: parsed.records.len(),
        chunk_count: chunks.len(),
        max_chunk_bytes: chunks.iter().map(|c| c.size_bytes).max().unwrap_or(0),
        raw_digest,
        extraction,
    };
    write_manifest(&options.output_dir, &summary, &chunks)?;
    Ok(summary)
}

/// Validate an output directory against raw input records and discovery metadata.
pub fn validate_output_dir(
    input: &Path,
    output_dir: &Path,
    max_bytes: usize,
) -> Result<Vec<ChunkInfo>, Error> {
    let parsed = parse_raw_file(input)?;
    let mut chunks = discover_chunks(output_dir, max_bytes)?;
    chunks.sort_by(|a, b| a.filename.cmp(&b.filename));
    validate_written_chunks(output_dir, &parsed.records, &chunks)?;
    Ok(chunks)
}

fn discover_chunks(output_dir: &Path, max_bytes: usize) -> Result<Vec<ChunkInfo>, Error> {
    let mut chunks = Vec::new();
    if !output_dir.exists() {
        return Ok(chunks);
    }
    for entry in fs::read_dir(output_dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("chr")
            && Path::new(&name)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("txt"))
        {
            let metadata = entry.metadata()?;
            let file_len = metadata.len();
            if file_len > u64::try_from(max_bytes).unwrap_or(u64::MAX) {
                return Err(Error::Validation(format!(
                    "invalid chunk {name}: size {file_len} exceeds {max_bytes} bytes"
                )));
            }
            let bytes = fs::read(entry.path())?;
            let digest = blake3::hash(&bytes).to_hex().to_string();
            let text = String::from_utf8(bytes)
                .map_err(|_| Error::Validation(format!("{} is not valid UTF-8", name)))?;
            let mut lines = text.lines();
            let header = lines
                .next()
                .ok_or_else(|| Error::Validation(format!("empty chunk {name}")))?;
            let columns = lines
                .next()
                .ok_or_else(|| Error::Validation(format!("chunk {name} is missing its column header")))?;
            if columns != crate::chunk::COLUMN_HEADER.trim_end() {
                return Err(Error::Validation(format!("chunk {name} has an invalid column header")));
            }
            let (header_filename, chromosome, start_position, end_position, snp_count) =
                parse_header_line(header)?;
            if header_filename != name {
                return Err(Error::Validation(format!("chunk {name} metadata names {header_filename}")));
            }
            let parts: Vec<_> = lines.collect();
            if parts.is_empty() {
                return Err(Error::Validation(format!("empty chunk {name}")))?;
            }
            let first = parts[0];
            let last = parts[parts.len() - 1];
            let data_chromosome = first.split('\t').nth(1).unwrap_or("0").parse::<u8>().unwrap_or(0);
            let data_start_position = first.split('\t').nth(2).unwrap_or("0").parse::<u64>().unwrap_or(0);
            let data_end_position = last.split('\t').nth(2).unwrap_or("0").parse::<u64>().unwrap_or(0);
            if chromosome.code() != data_chromosome
                || start_position != data_start_position
                || end_position != data_end_position
                || snp_count != parts.len()
            {
                return Err(Error::Validation(format!("chunk {name} metadata does not match its data")));
            }
            chunks.push(ChunkInfo {
                filename: name,
                chromosome,
                start_position,
                end_position,
                snp_count,
                size_bytes: text.len(),
                digest,
            });
        }
    }
    Ok(chunks)
}

/// Re-read generated chunks and prove that they contain the sorted input exactly once.
///
/// # Errors
///
/// Returns an error when a chunk is malformed, changes size, or differs from
/// the deterministic sorted input.
pub fn validate_written_chunks(
    output_dir: &Path,
    records: &[SnpRecord],
    chunks: &[ChunkInfo],
) -> Result<(), Error> {
    let mut observed = Vec::with_capacity(records.len());
    for chunk in chunks {
        let path = output_dir.join(&chunk.filename);
        let bytes = fs::read(&path)?;
        let digest = blake3::hash(&bytes).to_hex().to_string();
        if chunk.digest.is_empty() {
            return Err(Error::Validation(format!(
                "{} has an empty digest",
                chunk.filename
            )));
        }
        if digest != chunk.digest {
            return Err(Error::Validation(format!(
                "{} digest changed after writing",
                chunk.filename
            )));
        }
        let text = String::from_utf8(bytes)
            .map_err(|_| Error::Validation(format!("{} is not valid UTF-8", chunk.filename)))?;
        if text.len() != chunk.size_bytes {
            return Err(Error::Validation(format!(
                "{} changed size after writing",
                chunk.filename
            )));
        }
        let mut lines = text.lines();
        let header = lines.next().ok_or_else(|| {
            Error::Validation(format!("{} is missing its metadata header", chunk.filename))
        })?;
        let expected_header = crate::chunk::header_line(
            &chunk.filename,
            chunk.chromosome,
            chunk.start_position,
            chunk.end_position,
            chunk.snp_count,
        )
        .trim_end()
        .to_owned();
        if header != expected_header {
            return Err(Error::Validation(format!(
                "{} has a non-deterministic metadata header",
                chunk.filename
            )));
        }
        if lines.next() != Some(crate::chunk::COLUMN_HEADER.trim_end()) {
            return Err(Error::Validation(format!(
                "{} is missing its four-column header",
                chunk.filename
            )));
        }
        for (line_number, line) in lines.enumerate() {
            let fields: Vec<_> = line.split('\t').collect();
            if fields.len() != 4 {
                return Err(Error::Validation(format!(
                    "{} line {} is not four-column TSV",
                    chunk.filename,
                    line_number + 3
                )));
            }
            let chromosome = fields[1].parse::<u8>().map_err(|_| {
                Error::Validation(format!("{} has invalid chromosome", chunk.filename))
            })?;
            let position = fields[2].parse::<u64>().map_err(|_| {
                Error::Validation(format!("{} has invalid position", chunk.filename))
            })?;
            let record = SnpRecord {
                rsid: fields[0].to_owned(),
                chromosome: Chromosome::from_code(chromosome)?,
                position,
                allele1: fields[3].chars().next().ok_or_else(|| {
                    Error::Validation(format!("{} has missing allele", chunk.filename))
                })?,
                allele2: fields[3].chars().nth(1).unwrap_or(' '),
            };
            observed.push(record);
        }
    }
    if observed.len() != records.len() {
        return Err(Error::Validation(format!(
            "chunk record count mismatch: expected {}, found {}",
            records.len(),
            observed.len()
        )));
    }
    for (index, (expected, found)) in records.iter().zip(observed.iter()).enumerate() {
        if expected != found {
            return Err(Error::Validation(format!(
                "record mismatch at sorted index {index}: expected {expected:?}, found {found:?}"
            )));
        }
    }
    Ok(())
}

fn digest_records(records: &[SnpRecord]) -> String {
    let mut hasher = blake3::Hasher::new();
    for record in records {
        hasher.update(record.canonical_line().as_bytes());
    }
    hasher.finalize().to_hex().to_string()
}

fn write_manifest(
    output_dir: &Path,
    summary: &RunSummary,
    chunks: &[ChunkInfo],
) -> Result<(), Error> {
    let path = output_dir.join("genome_manifest.json");
    let manifest = IntegrityManifest {
        schema_version: 1,
        generator: "genome-splitter",
        input_filename: &summary.input_name,
        total_rows: summary.total_rows,
        max_chunk_bytes: summary.max_chunk_bytes,
        raw_digest: &summary.raw_digest,
        chunks,
        extraction: summary.extraction.as_ref(),
    };
    let content = serde_json::to_string_pretty(&manifest)
        .map_err(|err| Error::Validation(err.to_string()))?;
    fs::write(path, content)?;
    Ok(())
}
