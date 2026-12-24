#!/bin/bash
# Records the conformance cases from the release binary.
# Review every expected output by eye before committing it, because a recorded output is only as right as the program that made it.
set -e
cd "$(dirname "$0")/../.."
BIN=./target/release/operation_fingerprint
CASES=conformance/cases
rm -rf "$CASES"
mkdir -p "$CASES"
make_case() {
  name="$1"; shift
  mkdir -p "$CASES/$name"
  printf '%s\n' "$@" > "$CASES/$name/arguments.txt"
  set +e
  "$BIN" "$@" > "$CASES/$name/expected_output.txt" 2>/dev/null
  echo $? > "$CASES/$name/expected_exit_code.txt"
  set -e
}
COMMON="--log_level error --current_date 2026-12-23"
I=conformance/inputs
make_case hash_standardize_training hash $I/sample_standardize_training.py $COMMON
make_case hash_standardize_serving hash $I/sample_standardize_serving.py $COMMON
make_case hash_standardize_handwritten hash $I/sample_standardize_handwritten.py $COMMON
make_case hash_eval_warning hash $I/sample_eval_block.py $COMMON
make_case hash_eval_warning_gate_fails hash $I/sample_eval_block.py --fail_on_unparseable $COMMON
make_case hash_sql_window hash $I/sample_standardize_window.sql $COMMON
make_case hash_sql_broken_template hash $I/sample_broken_template.sql $COMMON
make_case hash_onnx_resize hash $I/sample_resize_nearest.onnx $COMMON
make_case hash_tensorflow_resize hash $I/sample_resize_nearest.pb $COMMON
make_case hash_missing_file hash $I/no_such_file.py $COMMON
make_case diff_training_serving_equivalent diff $I/sample_standardize_training.py $I/sample_standardize_serving.py $COMMON
make_case diff_training_sample_deviation_drift diff $I/sample_standardize_training.py $I/sample_standardize_sample_deviation.py $COMMON
make_case diff_resize_interpolation_drift diff $I/sample_resize_bilinear.py $I/sample_resize_nearest.py $COMMON
make_case diff_onnx_tensorflow_equivalent diff $I/sample_resize_nearest.onnx $I/sample_resize_nearest.pb $COMMON
make_case diff_text_with_parameters diff $I/sample_standardize_training.py $I/sample_standardize_sample_deviation.py --show_parameters --output_format text $COMMON
make_case scan_samples_json scan_repository $I $COMMON
make_case scan_samples_sarif scan_repository $I --output_format sarif $COMMON
make_case scan_samples_dot scan_repository $I --output_format dot $COMMON
make_case scan_samples_text scan_repository $I --output_format text $COMMON
make_case scan_gate_fails_on_near_duplicate scan_repository $I --fail_on_near_duplicate --output_format text $COMMON
make_case scan_expired_waiver scan_repository $I --output_format text --log_level error --current_date 2028-01-01
make_case scan_with_waiver_file scan_repository $I --waiver_file conformance/waivers.json --fail_on_exact_duplicate --output_format text --log_level error --current_date 2026-12-23
make_case scan_against_baseline scan_repository $I --baseline_manifest conformance/cases/hash_standardize_training/expected_output.txt --only_paths_listed_in conformance/changed_paths.txt --output_format text $COMMON
make_case list_aliases_text list_aliases --output_format text $COMMON
make_case validate_starter_alias_table validate_manifest alias_tables/starter_alias_table.json $COMMON
make_case validate_invalid_document validate_manifest conformance/invalid_manifest.json $COMMON
make_case validate_repeated_key_document validate_manifest conformance/repeated_key_manifest.json $COMMON
