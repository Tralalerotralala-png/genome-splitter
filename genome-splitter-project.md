# genome-splitter project note

Public source: https://github.com/Tralalerotralala-png/genome-splitter
Stable release: https://github.com/Tralalerotralala-png/genome-splitter/releases/tag/v0.1.0

## Purpose

`genome-splitter` is a deterministic Rust CLI for AncestryDNA-style
five-column TSV files. It preserves full rsIDs, sorts records deterministically,
writes chromosome-pure text chunks capped at 350 KiB by default, extracts two
labelled research panels, and re-reads its own output to prove row integrity.

## Privacy boundary

The public repository contains no raw genome, generated genotype output,
personal health information, or machine-specific path. Its fixture is
synthetic. Run the tool only in an isolated local directory and upload derived
files to Drive after validation.

## Local usage

```text
genome-splitter run <raw-file> <output-dir>
genome-splitter validate <raw-file> <output-dir>
```

Expected outputs are `chr*.txt`, `INDEX_genome_chunks.md`,
`beyond_health_traits_extract.txt`, `extended_clinical_pgx_extract.txt`, and
`genome_summary_stats.md`. The research/PGx extract is not medical advice.

## Verification

The repository's CI runs formatting, tests, and clippy with warnings denied.
The local validator compares every canonical chunk row with the sorted input,
checks the byte ceiling, and records a stable BLAKE3 digest without publishing
the genome.

