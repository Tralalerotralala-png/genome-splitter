# genome-splitter project note

Public source: https://github.com/Tralalerotralala-png/genome-splitter

## Purpose

`genome-splitter` is a deterministic Rust CLI for AncestryDNA-style
five-column TSV files. It preserves full rsIDs, sorts records deterministically,
writes chromosome-pure text chunks capped at 350 KiB by default, extracts two
labelled research panels, and validates every output row.

## Privacy boundary

The repository contains only generic source code and a synthetic fixture. It
intentionally contains no raw genome, generated genotype output, run manifest,
personal health information, input filename, machine-specific path, or per-run
digest. Run the tool only in an isolated local directory and keep all real
inputs and outputs outside Git.

## Outputs

Each run writes chromosome chunks, `INDEX_genome_chunks.md`,
`genome_manifest.json`, `genome_summary_stats.md`,
`beyond_health_traits_extract.txt`, and
`extended_clinical_pgx_extract.txt`.

The JSON manifest records the run schema, row count, sorted-record digest, and
a BLAKE3 digest for every chunk. The validator checks chunk size, UTF-8,
headers, chromosome purity, row order, row count, and per-chunk digest.

Never commit those outputs, a raw input, or a manifest. The repository's
`.gitignore` blocks the usual raw and generated-data extensions and directories;
review `git status` before every commit.

## Local usage

```text
genome-splitter run <raw-file> <output-dir>
genome-splitter validate <raw-file> <output-dir>
```

The research and PGx extracts are informational only and are not medical advice.

