use std::fs;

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
    let first_chunk = fs::read_to_string(output.join("chr01_p01.txt")).expect("chunk");
    assert!(first_chunk.contains("rs100\t1\t10\tAA"));
    assert!(first_chunk.contains("rs150\t1\t15\tGA"));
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
