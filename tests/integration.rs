use std::fs::{self, OpenOptions};
use std::io::Write;

use genome_splitter::{DEFAULT_MAX_CHUNK_BYTES, RunOptions, parse_raw_file, run};

#[test]
fn synthetic_run_is_sorted_and_complete() {
    let temp = tempfile::tempdir().expect("tempdir");
    let output = temp.path().join("out");
    let input = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/synthetic_raw.txt");
    let summary = run(&RunOptions {
        input,
        output_dir: output.clone(),
        max_chunk_bytes: DEFAULT_MAX_CHUNK_BYTES,
        write_extracts: true,
    })
    .expect("run");
    assert_eq!(summary.total_rows, 5);
    assert_eq!(summary.chunk_count, 4);
    assert!(summary.max_chunk_bytes < DEFAULT_MAX_CHUNK_BYTES);
    let index = fs::read_to_string(output.join("INDEX_genome_chunks.md")).expect("index");
    assert!(index.contains("Result: **PASS**"));
    let manifest = fs::read_to_string(output.join("genome_manifest.json")).expect("manifest");
    assert!(manifest.contains("\"schema_version\": 1"));
    assert!(manifest.contains("\"digest\":"));
    let first_chunk = fs::read_to_string(output.join("chr01_p01.txt")).expect("chunk");
    assert!(first_chunk.contains("rs100\t1\t10\tAA"));
    assert!(first_chunk.contains("rs150\t1\t15\tGA"));
}

#[test]
fn chunk_header_parser_rejects_metadata_drift() {
    let parsed = genome_splitter::parse_header_line(
        "# AncestryDNA V2.0 GRCh37+ | Chunk: chr01_p01.txt | Chr: 1 | Pos: 10-15 | SNPs: 2",
    )
    .expect("valid header");
    assert_eq!(parsed.0, "chr01_p01.txt");
    assert_eq!(parsed.1.code(), 1);
    assert_eq!(parsed.2, 10);
    assert_eq!(parsed.3, 15);
    assert_eq!(parsed.4, 2);
    assert!(genome_splitter::parse_header_line("# broken").is_err());
    assert!(
        genome_splitter::parse_header_line(
            "# AncestryDNA V2.0 GRCh37+ | Chunk: ../escape.txt | Chr: 1 | Pos: 10-15 | SNPs: 2"
        )
        .is_err()
    );
}

#[test]
fn chunk_digest_detects_tampering() {
    let temp = tempfile::tempdir().expect("tempdir");
    let output = temp.path().join("out");
    fs::create_dir_all(&output).expect("output dir");
    let input = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/synthetic_raw.txt");
    let parsed = parse_raw_file(&input).expect("parse");
    let chunks = genome_splitter::write_chunks(
        &output,
        &parsed.records,
        &genome_splitter::ChunkOptions {
            max_bytes: DEFAULT_MAX_CHUNK_BYTES,
        },
    )
    .expect("write chunks");
    let mut file = OpenOptions::new()
        .append(true)
        .open(output.join(&chunks[0].filename))
        .expect("open chunk");
    file.write_all(b"tamper").expect("tamper chunk");
    let error = genome_splitter::validate_written_chunks(&output, &parsed.records, &chunks)
        .expect_err("tampered chunk must fail validation");
    assert!(error.to_string().contains("digest changed"));
}

#[test]
fn a_small_ceiling_splits_without_losing_rows() {
    let temp = tempfile::tempdir().expect("tempdir");
    let output = temp.path().join("out");
    let input = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/synthetic_raw.txt");
    let summary = run(&RunOptions {
        input,
        output_dir: output,
        max_chunk_bytes: 120,
        write_extracts: false,
    })
    .expect("run");
    assert!(summary.chunk_count > 4);
    assert_eq!(summary.total_rows, 5);
}

#[test]
fn malformed_input_fails_loudly() {
    let temp = tempfile::tempdir().expect("tempdir");
    let input = temp.path().join("bad.txt");
    fs::write(
        &input,
        "rsid\tchromosome\tposition\tallele1\tallele2\nrs1\t99\t1\tA\tA\n",
    )
    .expect("write");
    let error = parse_raw_file(&input).expect_err("invalid chromosome must fail");
    assert!(error.to_string().contains("chromosome code 99"));
}

#[test]
fn multi_character_alleles_fail_before_writing() {
    let temp = tempfile::tempdir().expect("tempdir");
    let input = temp.path().join("bad-allele.txt");
    fs::write(
        &input,
        "rsid\tchromosome\tposition\tallele1\tallele2\nrs1\t1\t1\tAA\tA\n",
    )
    .expect("write");
    let error = parse_raw_file(&input).expect_err("multi-character allele must fail");
    assert!(error.to_string().contains("single-character allele"));
}

#[test]
fn rerun_refuses_to_modify_existing_output() {
    let temp = tempfile::tempdir().expect("tempdir");
    let input = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/synthetic_raw.txt");
    let mut options = RunOptions {
        input,
        output_dir: temp.path().join("out"),
        max_chunk_bytes: DEFAULT_MAX_CHUNK_BYTES,
        write_extracts: true,
    };
    run(&options).expect("first run");
    let manifest = options.output_dir.join("genome_manifest.json");
    let before = fs::read(&manifest).expect("original manifest");
    options.write_extracts = false;
    let error = run(&options).expect_err("nonempty output must be rejected");
    assert!(error.to_string().contains("output directory must be empty"));
    assert_eq!(fs::read(manifest).expect("preserved manifest"), before);
}

#[test]
fn cli_validates_three_digit_chunk_numbers() {
    use std::fmt::Write as _;
    use std::process::Command;

    let temp = tempfile::tempdir().expect("tempdir");
    let input = temp.path().join("synthetic.tsv");
    let output = temp.path().join("out");
    let mut data = String::from("rsid\tchromosome\tposition\tallele1\tallele2\n");
    for i in 1..=150 {
        writeln!(data, "rs{i:06}\t1\t{i}\tA\tA").expect("synthetic row");
    }
    fs::write(&input, data).expect("write synthetic input");
    for command in ["run", "validate"] {
        let result = Command::new(env!("CARGO_BIN_EXE_genome-splitter"))
            .arg(command)
            .arg(&input)
            .arg(&output)
            .args(["--max-bytes", "120"])
            .output()
            .expect("run CLI");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(output.join("chr01_p100.txt").is_file());
    }
}
