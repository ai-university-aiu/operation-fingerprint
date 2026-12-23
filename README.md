<h1 align="center">Operation Fingerprint</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache--2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/status-0.1.0%20built-green?style=for-the-badge" alt="status 0.1.0%20built">
  <img src="https://img.shields.io/badge/version-0.1.0-blue?style=for-the-badge" alt="version 0.1.0">
</p>

<p align="center"><strong>Reduces every operation in preprocessing code and model graphs to one canonical description with a content-addressed fingerprint, so duplicates are caught before merge.</strong></p>

---

## What is Operation Fingerprint?

> operation-fingerprint reads preprocessing code and model graphs, reduces every operation in them to one canonical description, and stamps that description with a content-addressed fingerprint, so that duplicate and near-duplicate operations are caught before code is merged.

## Status: version 0.1.0 is built

Version 0.1.0 is working, tested Rust. The command `cargo test` runs 28 tests and all 28 pass, and `cargo build --release` is green. Everything was run on one Linux machine only. macOS, Windows, and every cloud platform are untested.

**What is built:** the commands `hash`, `diff`, `scan_repository`, `validate_manifest`, and `list_aliases`. Input from Python, SQL, ONNX graph files, and TensorFlow graph files. A starter alias table in `alias_tables/`, normalization, the specification hash and the syntax tree hash, MinHash and SimHash similarity, waivers, JSON, text, DOT, and SARIF output, 11 JSON schemas in `schemas/`, the exit codes, and a 26-case byte-exact conformance suite in `conformance/`.

**NOT BUILT:** the `serve` REST command (it prints a not built message and exits with 2), the Google Cloud, Amazon Web Services, and Azure storage adapters (cloud addresses exit with 3), the secret store adapter, the thin libraries for other languages, tracing and metrics, the run-time limit, tests on four platforms, and the software bill of materials with signatures.

## Build and use

```
cargo build --release
cargo test

target/release/operation_fingerprint hash conformance/inputs/sample_standardize_training.py --output_format text
target/release/operation_fingerprint diff conformance/inputs/sample_resize_bilinear.py conformance/inputs/sample_resize_nearest.py --output_format text --show_parameters
target/release/operation_fingerprint scan_repository conformance/inputs --output_format text --fail_on_near_duplicate
```

Exit codes: 0 success, 1 a finding or failed gate, 2 configuration or schema error, 3 unreadable input or location, 4 internal error. The Demonstration document shows real output.

## The documents

| Document | What it holds |
|---|---|
| [Definition](docs/1_Definition_v1.txt) | what the tool is, what it is not, and why it exists (the vision) |
| [Specification](docs/2_Specification_v1.txt) | the full product requirements |
| [Pseudocode](docs/3_Pseudocode_v2.txt) | every algorithm, written in English Readable Code |
| [Architecture](docs/4_Architecture_v1.txt) | the Rust design and the platform adapters |
| [Refinement](docs/5_Refinement_v2.txt) | the test plan, risks, and gate checklist |
| [Completion](docs/6_Completion_v2.txt) | the honest status report |
| [Demonstration](docs/7_Demonstration_v2.txt) | the plan for showing the tool to the world |
| [Announcing paper](paper/operation_fingerprint_paper_v1.txt) | the scientific paper that announces version 0.1.0 |

## How it is built

- **Portable.** Runs on open source software with no cloud account, and on Google Cloud Platform, Amazon Web Services, and Microsoft Azure, with the open source path first.
- **Reachable from any language.** One Rust core, a JSON command-line interface, JSON schemas, a REST interface, and thin official libraries for Python, Java, JavaScript or TypeScript, Go, and C Sharp.
- **Independent.** This tool stands alone, with no shared library between it and the other five tools of the family.
- **Readable.** Names are whole English words, and code carries English Readable Code comments with a Purpose clause on every function, block, and line.

## The rules this repository follows

Read [CONSTITUTION.md](CONSTITUTION.md) for the full text: The Portability Commandment, The Language Reach Commandment, The English Readable Code Commandment, The Documentation-First Commandment, The Names-Not-Numbers Commandment, The Scientific Paper Commandment, The Whole-Word Commandment, and the Ratified Decisions.

## License

Apache-2.0. See [LICENSE](LICENSE).

---

<p align="center">Part of the <strong>AIU</strong> (Artificial Intelligence University) family of open standards and tools.</p>
