# Changelog

## 0.1.0

- Initial sanitized Rust implementation.
- Deterministic chromosome-aware chunk writer with integrity index.
- Trait and research/PGx target extraction.
- Summary report, validator command, synthetic fixture, and CI.

## Unreleased

- Add a machine-readable integrity manifest with per-chunk BLAKE3 digests.
- Harden validation so chunk metadata must match the data rows exactly.
- Serialize `--json` output through `serde_json` for safe escaping.

