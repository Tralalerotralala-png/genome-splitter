use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use serde::Serialize;

use crate::{Chromosome, Error, SnpRecord};

#[derive(Debug, Clone, Copy)]
pub struct ChunkOptions {
    pub max_bytes: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChunkInfo {
    pub filename: String,
    pub chromosome: Chromosome,
    pub start_position: u64,
    pub end_position: u64,
    pub snp_count: usize,
    pub size_bytes: usize,
    /// BLAKE3 digest of the complete chunk, including both headers.
    pub digest: String,
}

/// Write deterministic chromosome-pure chunks and their integrity index.
///
/// # Errors
///
/// Returns an error when an output cannot be written, a record cannot fit the
/// configured ceiling, or the generated index does not reconcile.
pub fn write_chunks(
    output_dir: &Path,
    records: &[SnpRecord],
    options: &ChunkOptions,
) -> Result<Vec<ChunkInfo>, Error> {
    let mut by_chromosome: BTreeMap<Chromosome, Vec<&SnpRecord>> = BTreeMap::new();
    for record in records {
        by_chromosome
            .entry(record.chromosome)
            .or_default()
            .push(record);
    }
    let mut infos = Vec::new();
    for (chromosome, chromosome_records) in by_chromosome {
        let mut start = 0;
        let mut part = 1usize;
        while start < chromosome_records.len() {
            let filename = format!("{}_p{part:02}.txt", chromosome.filename_label());
            let mut end = start;
            let mut data_bytes = 0usize;
            while end < chromosome_records.len() {
                let line_bytes = chromosome_records[end].canonical_line().len();
                let candidate_count = end - start + 1;
                let header = header_line(
                    &filename,
                    chromosome,
                    chromosome_records[start].position,
                    chromosome_records[end].position,
                    candidate_count,
                );
                let column_header_bytes = "rsid\tchr\tpos\tgt\n".len();
                if header.len() + column_header_bytes + data_bytes + line_bytes > options.max_bytes
                {
                    break;
                }
                data_bytes += line_bytes;
                end += 1;
            }
            if end == start {
                return Err(Error::InvalidInput(format!(
                    "SNP at chromosome {} position {} cannot fit in the {} byte ceiling",
                    chromosome, chromosome_records[start].position, options.max_bytes
                )));
            }
            let selected = &chromosome_records[start..end];
            let header = header_line(
                &filename,
                chromosome,
                selected[0].position,
                selected[selected.len() - 1].position,
                selected.len(),
            );
            let path = output_dir.join(&filename);
            let mut file = File::create(&path)?;
            file.write_all(header.as_bytes())?;
            file.write_all(b"rsid\tchr\tpos\tgt\n")?;
            for record in selected {
                file.write_all(record.canonical_line().as_bytes())?;
            }
            file.flush()?;
            let size_bytes = usize::try_from(fs::metadata(&path)?.len()).map_err(|_| {
                Error::Validation(format!("{filename} is too large for this platform"))
            })?;
            if size_bytes > options.max_bytes {
                return Err(Error::Validation(format!(
                    "{} is {} bytes, above the {} byte ceiling",
                    filename, size_bytes, options.max_bytes
                )));
            }
            let digest = blake3::hash(&fs::read(&path)?).to_hex().to_string();
            infos.push(ChunkInfo {
                filename,
                chromosome,
                start_position: selected[0].position,
                end_position: selected[selected.len() - 1].position,
                snp_count: selected.len(),
                size_bytes,
                digest,
            });
            start = end;
            part += 1;
        }
    }
    write_index(output_dir, records.len(), &infos)?;
    Ok(infos)
}

pub(crate) fn header_line(
    filename: &str,
    chromosome: Chromosome,
    start_position: u64,
    end_position: u64,
    count: usize,
) -> String {
    format!(
        "# AncestryDNA V2.0 GRCh37+ | Chunk: {filename} | Chr: {} | Pos: {start_position}-{end_position} | SNPs: {count}\n",
        chromosome.label()
    )
}

/// Parse and validate a deterministic chunk metadata header.
///
/// # Errors
///
/// Returns an error when the header does not match the writer's schema.
pub fn parse_header_line(line: &str) -> Result<(String, Chromosome, u64, u64, usize), Error> {
    let parts: Vec<_> = line.split(" | ").collect();
    if parts.len() != 5 || parts[0] != "# AncestryDNA V2.0 GRCh37+" {
        return Err(Error::Validation(
            "invalid chunk metadata header".to_owned(),
        ));
    }
    let filename = parts[1]
        .strip_prefix("Chunk: ")
        .filter(|value| !value.is_empty())
        .ok_or_else(|| Error::Validation("chunk header is missing its filename".to_owned()))?;
    validate_chunk_filename(filename)?;
    let chromosome = parts[2]
        .strip_prefix("Chr: ")
        .ok_or_else(|| Error::Validation("chunk header is missing its chromosome".to_owned()))
        .and_then(Chromosome::from_label)?;
    let positions = parts[3].strip_prefix("Pos: ").ok_or_else(|| {
        Error::Validation("chunk header is missing its position range".to_owned())
    })?;
    let (start, end) = positions.split_once('-').ok_or_else(|| {
        Error::Validation("chunk header has an invalid position range".to_owned())
    })?;
    let start_position = start
        .parse::<u64>()
        .map_err(|_| Error::Validation("chunk header has an invalid start position".to_owned()))?;
    let end_position = end
        .parse::<u64>()
        .map_err(|_| Error::Validation("chunk header has an invalid end position".to_owned()))?;
    let snp_count = parts[4]
        .strip_prefix("SNPs: ")
        .ok_or_else(|| Error::Validation("chunk header is missing its SNP count".to_owned()))?
        .parse::<usize>()
        .map_err(|_| Error::Validation("chunk header has an invalid SNP count".to_owned()))?;
    Ok((
        filename.to_owned(),
        chromosome,
        start_position,
        end_position,
        snp_count,
    ))
}

pub(crate) fn validate_chunk_filename(filename: &str) -> Result<(), Error> {
    let path = Path::new(filename);
    if filename.is_empty()
        || path.is_absolute()
        || path.components().count() != 1
        || !path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("txt"))
    {
        return Err(Error::Validation(format!(
            "unsafe chunk filename {filename:?}"
        )));
    }
    Ok(())
}

fn write_index(output_dir: &Path, total_rows: usize, chunks: &[ChunkInfo]) -> Result<(), Error> {
    let sum: usize = chunks.iter().map(|chunk| chunk.snp_count).sum();
    let mut output = String::from(concat!(
        "# Genome Chunk Index\n\n",
        "Deterministic, privacy-preserving index generated by `genome-splitter`.\n\n",
        "| Filename | Chromosome | Start Pos | End Pos | SNP Count | Size (KB) | BLAKE3 |\n",
        "|---|---:|---:|---:|---:|---:|---|\n",
    ));
    for chunk in chunks {
        let _ = writeln!(
            output,
            "| `{}` | {} | {} | {} | {} | {:.2} | `{}` |\n",
            chunk.filename,
            chunk.chromosome.label(),
            chunk.start_position,
            chunk.end_position,
            chunk.snp_count,
            f64::from(u32::try_from(chunk.size_bytes).map_err(|_| {
                Error::Validation(format!("{} is too large for a report", chunk.filename))
            })?) / 1024.0,
            chunk.digest
        );
    }
    let _ = writeln!(
        output,
        "\n## Integrity\n\n- Raw SNP rows: **{total_rows}**\n- Sum of chunk SNP counts: **{sum}**\n- Dropped rows: **{}**\n- Duplicated rows introduced by writer: **0**\n- Result: **{}**\n",
        total_rows.saturating_sub(sum),
        if sum == total_rows { "PASS" } else { "FAIL" }
    );
    fs::write(output_dir.join("INDEX_genome_chunks.md"), output)?;
    if sum != total_rows {
        return Err(Error::Validation(
            "chunk counts do not equal raw row count".to_owned(),
        ));
    }
    Ok(())
}
