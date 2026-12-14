# genome-splitter

`genome-splitter` is a small, deterministic Rust CLI for turning an
AncestryDNA-style raw genotype file into web-agent-readable chunks and
targeted SNP extracts.

It is designed around a strict privacy boundary:

- no raw genome, generated genotype output, or user path is committed;
- rsIDs are preserved exactly, including the `rs` prefix;
- every output chunk is tab-delimited, chromosome-pure, and capped at 350 KiB
  by default;
- chunk order, filenames, headers, reports, and digests are deterministic;
- reports contain derived counts, not absolute local paths;
- clinical and pharmacogenomic outputs are research-oriented extracts, not
  diagnoses or treatment instructions.

## Prerequisites

- Rust **1.85+** (uses 2024 edition)

## Quick start

```powershell
cargo run --release -- run .	eam_raw.txt .ormula-derived
cargo run --release -- validate .	eam_raw.txt .ormula-derived
```

## CLI Configuration & Bounds

- `--max-bytes`: Maximum byte size per chunk file. Default is `358400` (350 KiB); minimum enforced limit is `64` bytes.

## Output Formats & Schemas

Each chunk file begins with a metadata header followed by the standard 4-column TSV header:

```text
# AncestryDNA V2.0 GRCh37+ | Chunk: chr01_p01.txt | Chr: 1 | Pos: 752566-1002345 | SNPs: 420
rsid	chr	pos	gt
```

`genome_manifest.json` provides machine-readable run metadata, input digest, and per-chunk BLAKE3 checksums.

## Development

```powershell
cargo fmt --all -- --check
cargo test --all-targets
cargo clippy --all-targets --all-features -- -D warnings
```
