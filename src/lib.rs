//! Privacy-conscious parsing, deterministic chunking, and panel extraction.
//!
//! The crate never embeds a user's raw genome. It accepts a path at runtime,
//! writes only derived outputs, and keeps source paths out of generated reports.

mod chunk;
mod extract;
mod model;
mod parser;
mod report;

pub use chunk::{ChunkInfo, ChunkOptions, write_chunks};
pub use extract::{ExtractionSummary, write_panel_extracts};
pub use model::{Chromosome, SnpRecord};
pub use parser::{ParseResult, parse_raw_file};
pub use report::write_summary_report;

use std::fs;
use std::path::{Path, PathBuf};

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

#[derive(Debug, Clone)]
pub struct RunSummary {
    pub input_name: String,
    pub total_rows: usize,
    pub chunk_count: usize,
    pub max_chunk_bytes: usize,
    pub raw_digest: String,
    pub extraction: Option<ExtractionSummary>,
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
    let parsed = parse_raw_file(&options.input)?;
    fs::create_dir_all(&options.output_dir)?;

    let chunk_options = ChunkOptions {
        max_bytes: options.max_chunk_bytes,
    };
    let chunks = write_chunks(&options.output_dir, &parsed.records, &chunk_options)?;
    let extraction = if options.write_extracts {
        Some(write_panel_extracts(&options.output_dir, &parsed.records)?)
    } else {
        None
    };
    write_summary_report(
        &options.output_dir,
        &options.input,
        &parsed,
        &chunks,
        extraction.as_ref(),
    )?;

    let raw_digest = digest_records(&parsed.records);
    validate_written_chunks(&options.output_dir, &parsed.records, &chunks)?;

    Ok(RunSummary {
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
    })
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
        let text = fs::read_to_string(&path)?;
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
        if lines.next() != Some("rsid\tchr\tpos\tgt") {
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
            let (a1, a2) = split_genotype(fields[3]).ok_or_else(|| {
                Error::Validation(format!("{} has invalid genotype", chunk.filename))
            })?;
            observed.push(SnpRecord::new(
                fields[0].to_owned(),
                Chromosome::from_code(chromosome)?,
                position,
                a1,
                a2,
            ));
        }
    }
    if observed != records {
        return Err(Error::Validation(
            "chunk records differ from the deterministic sorted input".to_owned(),
        ));
    }
    Ok(())
}

fn split_genotype(genotype: &str) -> Option<(String, String)> {
    let mut chars = genotype.chars();
    let a1 = chars.next()?.to_string();
    let a2 = chars.next()?.to_string();
    if chars.next().is_some() {
        None
    } else {
        Some((a1, a2))
    }
}

pub(crate) fn digest_records(records: &[SnpRecord]) -> String {
    let mut hasher = blake3::Hasher::new();
    for record in records {
        hasher.update(record.canonical_line().as_bytes());
    }
    hasher.finalize().to_hex().to_string()
}
