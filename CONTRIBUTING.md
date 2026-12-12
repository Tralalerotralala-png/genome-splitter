# Contributing

Keep fixtures synthetic. Never commit raw genotype files, personal health
information, generated extracts, or local machine paths.

Before opening a pull request:

```powershell
cargo fmt --all -- --check
cargo test --all-targets
cargo clippy --all-targets --all-features -- -D warnings
```

Changes to parsing or chunk sizing should add a regression test that proves
row preservation and the byte ceiling. Changes to panel lists should explain
the source and keep the output labels research-oriented.

