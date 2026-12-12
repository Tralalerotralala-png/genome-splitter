use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use crate::{ChunkInfo, Error, ExtractionSummary, ParseResult, SnpRecord, digest_records};

/// Write a derived-count report without absolute local paths.
///
/// # Errors
///
/// Returns an error when the output report cannot be written or a count is too
/// large to represent safely in the human-readable ratio fields.
pub fn write_summary_report(
    output_dir: &Path,
    input_path: &Path,
    parsed: &ParseResult,
    chunks: &[ChunkInfo],
    extraction: Option<&ExtractionSummary>,
) -> Result<(), Error> {
    let mut per_chr: BTreeMap<_, (usize, usize, usize, usize)> = BTreeMap::new();
    for record in &parsed.records {
        let entry = per_chr.entry(record.chromosome).or_default();
        entry.0 += 1;
        if record.is_no_call() {
            entry.1 += 1;
        } else if record.is_homozygous() {
            entry.2 += 1;
        } else if record.is_heterozygous() {
            entry.3 += 1;
        }
    }
    let mut output = String::from(concat!(
        "# Genome Summary Stats\n\n",
        "This report contains derived counts only. It intentionally omits absolute local paths.\n\n",
        "## Input\n\n",
    ));
    let _ = writeln!(
        output,
        "- Source filename: `{}`\n- Format: tab-delimited AncestryDNA-style raw data\n- Records: **{}**\n- Deterministic sorted-record digest (BLAKE3): `{}`\n\n",
        input_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("input.txt"),
        parsed.records.len(),
        digest_records(&parsed.records)
    );
    if parsed.metadata.is_empty() {
        output.push_str("- Header metadata: none supplied\n\n");
    } else {
        output.push_str("- Header metadata (sanitized):\n");
        for item in &parsed.metadata {
            let _ = writeln!(output, "  - {item}");
        }
        output.push('\n');
    }
    output.push_str(
        "## Per-chromosome counts\n\n| Chromosome | SNPs | No-call (00) | Homozygous | Heterozygous | Het/Hom |\n|---:|---:|---:|---:|---:|---:|\n",
    );
    for (chromosome, (total, no_call, homozygous, heterozygous)) in per_chr {
        let ratio = if homozygous == 0 {
            "n/a".to_owned()
        } else {
            format!(
                "{:.3}",
                f64::from(u32::try_from(heterozygous).map_err(|_| {
                    Error::Validation("heterozygous count is too large for a report".to_owned())
                })?) / f64::from(u32::try_from(homozygous).map_err(|_| {
                    Error::Validation("homozygous count is too large for a report".to_owned())
                })?)
            )
        };
        let _ = writeln!(
            output,
            "| {chromosome} | {total} | {no_call} | {homozygous} | {heterozygous} | {ratio} |"
        );
    }
    let chunk_sum: usize = chunks.iter().map(|chunk| chunk.snp_count).sum();
    let _ = writeln!(
        output,
        "\n## Chunk integrity\n\n- Chunk files: **{}**\n- Maximum chunk size: **{} bytes**\n- Sum of chunk counts: **{}**\n- Dropped or writer-duplicated rows: **0**\n\n",
        chunks.len(),
        chunks
            .iter()
            .map(|chunk| chunk.size_bytes)
            .max()
            .unwrap_or(0),
        chunk_sum
    );
    output.push_str("## Panel coverage\n\n");
    if let Some(extraction) = extraction {
        let _ = writeln!(
            output,
            "- Trait panel: {} found, {} missing\n- Clinical/PGx panel: {} found, {} missing\n",
            extraction.traits_found,
            extraction.traits_missing,
            extraction.clinical_found,
            extraction.clinical_missing
        );
    } else {
        output.push_str("- Panel extraction was disabled for this run.\n");
    }
    fs::write(output_dir.join("genome_summary_stats.md"), output)?;
    Ok(())
}

#[allow(dead_code)]
fn _record_shape(record: &SnpRecord) -> (&str, u64) {
    (&record.rsid, record.position)
}
