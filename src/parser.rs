use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use crate::{Chromosome, Error, SnpRecord};

#[derive(Debug, Clone)]
pub struct ParseResult {
    pub records: Vec<SnpRecord>,
    pub metadata: Vec<String>,
    pub chromosome_counts: BTreeMap<Chromosome, usize>,
}

/// Parse and deterministically sort an AncestryDNA-style raw file.
///
/// # Errors
///
/// Returns an error for unreadable files, malformed rows, unsupported
/// chromosome codes, or an input with no records.
pub fn parse_raw_file(path: &Path) -> Result<ParseResult, Error> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let mut records = Vec::new();
    let mut metadata = Vec::new();
    let mut saw_header = false;
    for (line_index, line_result) in reader.lines().enumerate() {
        let line = line_result?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('#') {
            if metadata.is_empty() {
                metadata.push("metadata present (raw comment text omitted)".to_owned());
            }
            continue;
        }
        let fields: Vec<_> = line.split('\t').collect();
        if !saw_header && fields.len() == 5 && fields[0].eq_ignore_ascii_case("rsid") {
            saw_header = true;
            continue;
        }
        saw_header = true;
        if fields.len() != 5 {
            return Err(Error::InvalidInput(format!(
                "line {} has {} columns; expected 5 tab-delimited columns",
                line_index + 1,
                fields.len()
            )));
        }
        let chromosome = fields[1].parse::<u8>().map_err(|_| {
            Error::InvalidInput(format!("line {} has invalid chromosome", line_index + 1))
        })?;
        let chromosome = Chromosome::from_code(chromosome)?;
        let position = fields[2].parse::<u64>().map_err(|_| {
            Error::InvalidInput(format!("line {} has invalid position", line_index + 1))
        })?;
        if fields[0].is_empty() || fields[3].chars().count() != 1 || fields[4].chars().count() != 1
        {
            return Err(Error::InvalidInput(format!(
                "line {} has an empty rsID or a non-single-character allele",
                line_index + 1
            )));
        }
        records.push(SnpRecord::new(
            fields[0].to_owned(),
            chromosome,
            position,
            fields[3].to_owned(),
            fields[4].to_owned(),
        ));
    }
    if records.is_empty() {
        return Err(Error::InvalidInput("no SNP records were found".to_owned()));
    }
    records.sort_unstable();
    let mut chromosome_counts = BTreeMap::new();
    for record in &records {
        *chromosome_counts.entry(record.chromosome).or_insert(0) += 1;
    }
    Ok(ParseResult {
        records,
        metadata,
        chromosome_counts,
    })
}
