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

Version 0.1.0 is working, tested Rust. The command `cargo test` runs 40 tests and all 40 pass, `cargo test --all-features` runs 61 and all 61 pass (4 of them are emulator tests that only print a skip note unless `EMULATOR_TESTS=1` is set), `EMULATOR_TESTS=1 cargo test --all-features` was last run against local storage emulators at the previous version (54 tests then, all passing) and was not repeated for this change, and `cargo build --release` and `cargo build --release --all-features` are green. Everything was run on one Linux machine only. macOS and Windows are untested, and the cloud adapters were never run against a real cloud, only against free open source emulators.

**Repeated JSON keys are refused:** a JSON document that repeats a key inside one object is refused with exit code 2, naming the key, the line and the column (configuration, waiver, alias table, baseline manifest, diff side, `validate_manifest`).

**What is built:** the commands `hash`, `diff`, `scan_repository`, `validate_manifest`, and `list_aliases`. Input from Python, SQL, ONNX graph files, and TensorFlow graph files. A starter alias table in `alias_tables/`, normalization, the specification hash and the syntax tree hash, MinHash and SimHash similarity, waivers, JSON, text, DOT, and SARIF output, 11 JSON schemas in `schemas/`, the exit codes, and a 27-case byte-exact conformance suite in `conformance/`.

**NOT BUILT:** the `serve` REST command (it prints a not built message and exits with 2), any test of the Google Cloud, Amazon Web Services, and Azure storage adapters against a real cloud (the adapters are built behind optional features, tested against a simulated store and against free open source emulators, and in the default build cloud addresses exit with 3), the secret store adapter, the thin libraries for other languages, tracing and metrics, the run-time limit, tests on four platforms, and the software bill of materials with signatures.

## Cloud storage (optional, tested against emulators only, never against real clouds)

Three optional Cargo features add cloud storage through the open source `object_store` crate. The default build contains none of this code and has no new dependency.

All three switch on one shared base feature, named `cloud_storage` (it was called `cloud_common` before this rename, and nothing else changed). Building with `--features cloud_storage` alone adds the shared code, and each provider feature adds its own platform.

| Feature | Address form | Status |
|---|---|---|
| `google_cloud` | `gs://bucket/path` | adapter BUILT, reading and listing tested against the emulator fake-gcs-server 1.56.1, the adapter write tested against the emulator storage-testbench commit 34353fb with its limits (the bytes arrive, but that emulator lacks the ETag and Last-Modified headers and the XML-style listing, so the adapter reports exit code 3 on the write and cannot read or list there), real Google tests NOT RUN (untested) |
| `amazon_web_services` | `s3://bucket/path` | adapter BUILT, tested against the emulator moto 5.2.7, real-cloud tests NOT RUN (untested) |
| `microsoft_azure` | `abfss://container@account.dfs.core.windows.net/path` or `abfss://container/path` | adapter BUILT, tested against the emulator Azurite 3.38.0 through its blob endpoint only (it has no data lake endpoint), real-cloud tests NOT RUN (untested) |

```
cargo build --release --features google_cloud
cargo build --release --features amazon_web_services,microsoft_azure
cargo build --release --all-features
cargo test --all-features

target/release/operation_fingerprint scan_repository gs://my-bucket/preprocessing --output_format text
target/release/operation_fingerprint hash s3://my-bucket/jobs/clean.py --out s3://my-bucket/reports/clean.json
target/release/operation_fingerprint hash abfss://container@account.dfs.core.windows.net/jobs/clean.sql
```

Each platform uses its own standard credential search (environment variables, credential files, or an attached service identity), so the program never sees a secret and never prints one. A trailing slash is dropped, and an empty or dotted path segment is refused. A cloud address in a build without its feature exits with 3 and names the features. No platform is claimed as supported or tested against its real cloud. The version stays 0.1.0 because a new version would change the recorded conformance bytes.

### Testing against free open source emulators

The tests in `tests/emulator_storage.rs` run the real adapters against storage look-alikes on your own computer. They are skipped, with a printed note, unless `EMULATOR_TESTS=1` is set, so a plain `cargo test` never uses the network. Start the three emulators on 127.0.0.1 yourself, then run:

```
EMULATOR_TESTS=1 cargo test --all-features
```

| Platform | Emulator | Version tested | Licence (from its LICENSE file) | Where to get it | Address used |
|---|---|---|---|---|---|
| Amazon S3 | moto | 5.2.7 | Apache-2.0 | https://github.com/getmoto/moto (`pip install "moto[server]"`) | http://127.0.0.1:5001 |
| Google Cloud Storage | fake-gcs-server | 1.56.1 | BSD style, with the copyright held by its author | https://github.com/fsouza/fake-gcs-server | http://127.0.0.1:4443 |
| Azure Blob Storage | Azurite | 3.38.0 | MIT | https://github.com/Azure/Azurite (`npm install azurite`) | http://127.0.0.1:10000 |

The standard variables that point the real program at an emulator are `STORAGE_EMULATOR_HOST=127.0.0.1:4443` for Google, `AWS_ENDPOINT`, `AWS_ALLOW_HTTP=true`, `AWS_REGION` and dummy `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY` for Amazon, and `AZURE_STORAGE_USE_EMULATOR=true` for Azure, which uses the public development account of Azurite. Known limits: fake-gcs-server refuses the upload and delete the adapter sends, so writing to it is refused with exit code 3, storage-testbench accepts the upload but lacks the headers and listing the client needs (see below), and Azurite has no data lake endpoint. No real cloud is ever contacted by these tests.

**Safety note for `STORAGE_EMULATOR_HOST`:** this setting is for local test emulators only. When it is set, the Google adapter skips the real credential search, sends an empty credential and allows plain http to whatever address it names. Never set it in production, in a shared environment, or with real data, and point it only at a local address such as `127.0.0.1`. When it is absent or blank, nothing changes.

#### The Google write test against storage-testbench

The fourth emulator test, `test_google_cloud_testbench`, writes through the adapter to Google's own emulator and proves the stored bytes by reading them back through the emulator's JSON interface, which does not use the adapter. It uses the address in `GOOGLE_TESTBENCH_HOST` (default `127.0.0.1:9000`, never a real endpoint) and is skipped with a printed note unless `EMULATOR_TESTS=1`, and also when nothing answers at that address. The testbench is Apache-2.0 licensed (from its LICENSE file), at https://github.com/googleapis/storage-testbench, tested at commit 34353fb dated 2026-11-30. To get and run it:

```
git clone https://github.com/googleapis/storage-testbench
cd storage-testbench
python3 -m venv .venv
.venv/bin/pip install -e .
PATH="$PWD/.venv/bin:$PATH" python3 testbench_run.py 127.0.0.1 9000 10
EMULATOR_TESTS=1 cargo test --all-features --test emulator_storage test_google_cloud_testbench -- --nocapture
```

The virtual environment's `bin` folder must be on `PATH` because `testbench_run.py` looks for `gunicorn` by name. Buckets are made through its JSON interface, and the test names them with the prefix `operation-fingerprint-testbench` and removes them afterwards. Limits, all recorded by the test: its upload answer has no `ETag` header, so the adapter reports exit code 3 although the bytes arrived; its download and size answers lack `ETag` and `Last-Modified`, so the adapter cannot read, size or test existence there; and it has no XML-style listing, so the adapter cannot list there. Real Google was never contacted.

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
| [Pseudocode](docs/3_Pseudocode_v4.txt) | every algorithm, written in English Readable Code |
| [Architecture](docs/4_Architecture_v1.txt) | the Rust design and the platform adapters |
| [Refinement](docs/5_Refinement_v7.txt) | the test plan, risks, and gate checklist |
| [Completion](docs/6_Completion_v7.txt) | the honest status report |
| [Demonstration](docs/7_Demonstration_v7.txt) | the plan for showing the tool to the world |
| [Announcing paper](paper/operation_fingerprint_paper_v6.txt) | the scientific paper that announces version 0.1.0 |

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
