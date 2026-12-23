// Declare the shared helpers - Purpose: Reuse the fixed settings and the in-memory pipeline
mod common;
// Import the helpers - Purpose: Shorter test bodies
use common::{common_fingerprint, common_hash, common_settings, common_tree_hash};
// Import the alias table helpers - Purpose: Check the starter table
use operation_fingerprint::alias_table::{alias_table_check_conflicts, alias_table_parse, alias_table_starter};
// Import canonical JSON - Purpose: Check the exact bytes rules
use operation_fingerprint::canonical_json::canonical_json_compact;
// Import the difference module - Purpose: Check named drift
use operation_fingerprint::difference::{difference_compare_sides, difference_side_from_record};
// Import hashing - Purpose: Check known digest values
use operation_fingerprint::hashing::hashing_sha256_hex;
// Import matching and similarity - Purpose: Check the threshold and reproducibility
use operation_fingerprint::matching::{matching_classify_pair, PairClass};
// Import the number rule - Purpose: Check constants agree
use operation_fingerprint::normalization::constants::normalization_normalize_number_text;
// Import the waiver rules - Purpose: Check waiver validity
use operation_fingerprint::clock::CalendarDate;
// Import the waiver functions - Purpose: Check the waiver rules
use operation_fingerprint::waiver::{waiver_validate, Waiver, WaiverStatus};
// Import serde_json's macro - Purpose: Build JSON in tests
use serde_json::json;

// Name the first original function - Purpose: Reused by the rename test
const ORIGINAL: &str = "import numpy as np\n\n\ndef scale(values, factor):\n    # a comment\n    shifted = values - np.min(values)\n    return shifted * factor + 1.5\n";
// Name the renamed copy - Purpose: Every name, the layout and the comments differ
const RENAMED: &str = "import numpy as np\ndef rescale( numbers,multiplier ):\n    moved   = numbers - np.min( numbers )   # other comment\n    return multiplier*moved+1.5\n";

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Renaming variables, changing layout, and editing comments change neither hash
fn test_rename_changes_nothing() {
    // Compare the specification hashes - Purpose: Meaning is unchanged
    assert_eq!(common_hash(ORIGINAL), common_hash(RENAMED));
    // Compare the syntax tree hashes - Purpose: Structure is unchanged
    assert_eq!(common_tree_hash(ORIGINAL), common_tree_hash(RENAMED));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Swapped operands of commutative operations change nothing
fn test_reorder_changes_nothing() {
    // Create pairs of texts that differ only in operand order - Purpose: One pair per commutative operation
    let pairs = [("a + b", "b + a"), ("a * b", "b * a"), ("min(a, b)", "min(b, a)"), ("max(a, b)", "max(b, a)"), ("a and b", "b and a"), ("a or b", "b or a"), ("a == b", "b == a"), ("a + b + 3", "3 + b + a")];
    // Loop block: for each pair, compare the hashes - Purpose: Every operation is covered
    for (left, right) in pairs {
        // Build both functions - Purpose: Wrap each expression in a function
        let (first, second) = (format!("def f(a, b):\n    return {left}\n"), format!("def f(a, b):\n    return {right}\n"));
        // Compare - Purpose: Equal specification hashes
        assert_eq!(common_hash(&first), common_hash(&second), "{left} against {right}");
    }
    // Check that non-commutative operations still differ - Purpose: Sorting must not hide real differences
    assert_ne!(common_hash("def f(a, b):\n    return a - b\n"), common_hash("def f(a, b):\n    return b - a\n"));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Equal numbers written differently become one text
fn test_constants_agree() {
    // Loop block: for each spelling of one tenth of a millionth, normalize it - Purpose: All must agree
    for spelling in ["1e-7", "0.0000001", "1.0e-07", "1E-7", "0.00000010"] { assert_eq!(normalization_normalize_number_text(spelling), "1e-7"); }
    // Check plain forms - Purpose: Whole numbers, decimals, separators
    assert_eq!(normalization_normalize_number_text("1.0"), "1");
    // Check separators - Purpose: Underscores are ignored
    assert_eq!(normalization_normalize_number_text("1_000"), "1000");
    // Check a decimal - Purpose: Plain form below the exponent limit
    assert_eq!(normalization_normalize_number_text("0.50"), "0.5");
    // Check a large number - Purpose: Scientific form above the exponent limit
    assert_eq!(normalization_normalize_number_text("1e20"), "1e20");
    // Check hexadecimal - Purpose: Other bases
    assert_eq!(normalization_normalize_number_text("0xff"), "255");
    // Check a named constant against a literal inside code - Purpose: Epsilon as a constant equals epsilon as a literal
    assert_eq!(common_hash("EPSILON = 1e-7\n\n\ndef f(x):\n    return x + EPSILON\n"), common_hash("def f(x):\n    return x + 0.0000001\n"));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: StandardScaler and scale_to_z_score share one operation type and one specification hash
fn test_library_equivalents_agree() {
    // Define the scikit-learn copy - Purpose: One side of the pair
    let training = "from sklearn.preprocessing import StandardScaler\n\n\ndef f(x):\n    return StandardScaler().fit_transform(x)\n";
    // Define the tf.transform copy - Purpose: The other side
    let serving = "import tensorflow_transform as tft\n\n\ndef g(column):\n    return tft.scale_to_z_score(column)\n";
    // Compare the hashes - Purpose: They must agree
    assert_eq!(common_hash(training), common_hash(serving));
    // Check the operation type - Purpose: Both are z_score_normalize
    assert_eq!(common_fingerprint("a.py", training).records[0].operation_description.operation_type, "z_score_normalize");
    // Check an explicit setting equal to the default - Purpose: Defaults fill gaps
    assert_eq!(common_hash(training), common_hash("from sklearn.preprocessing import StandardScaler as Scaler\n\n\ndef f(x):\n    return Scaler(with_mean=True, with_std=True).fit_transform(x)\n"));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Hand-written arithmetic is recognized as a z-score, in Python and in SQL
fn test_hand_written_z_score_recognized() {
    // Define the hand-written Python - Purpose: Subtract the mean, divide by the standard deviation
    let by_hand = "import numpy as np\n\n\ndef f(x):\n    m = np.mean(x)\n    s = np.std(x)\n    return (x - m) / s\n";
    // Fingerprint it - Purpose: Run the pipeline
    let record = common_fingerprint("a.py", by_hand).records.remove(0);
    // Check the recognition - Purpose: The pattern recognizer decided
    assert_eq!((record.operation_description.operation_type.as_str(), record.operation_description.recognition_source.as_str()), ("z_score_normalize", "pattern_recognizer"));
    // Compare with the library call - Purpose: One hash for both
    assert_eq!(record.specification_hash, common_hash("from sklearn.preprocessing import StandardScaler\n\n\ndef f(x):\n    return StandardScaler().fit_transform(x)\n"));
    // Check the SQL form - Purpose: Window statistics are recognized too
    let sql = common_fingerprint("a.sql", "SELECT (price - AVG(price) OVER ()) / STDDEV_POP(price) OVER () AS scaled FROM orders");
    // Compare - Purpose: SQL and Python agree
    assert_eq!(sql.records[0].specification_hash, record.specification_hash);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Hashing a fixed text yields published digests, and canonical JSON follows its rules
fn test_known_digest_values_and_canonical_json() {
    // Check the published digest of abc - Purpose: Proves the SHA-256 code is the standard one
    assert_eq!(hashing_sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    // Check the empty digest - Purpose: Another published value
    assert_eq!(hashing_sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    // Check key order, spacing and number text - Purpose: Stored expected bytes
    assert_eq!(canonical_json_compact(&json!({"b": [1, 2.5, "x"], "a": {"d": null, "c": true}})), "{\"a\":{\"c\":true,\"d\":null},\"b\":[1,2.5,\"x\"]}");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The same tree always yields the same similarity vector, matching stored values
fn test_similarity_reproducible() {
    // Fingerprint the same text twice - Purpose: Check reproducibility
    let (first, second) = (common_fingerprint("a.py", ORIGINAL).records.remove(0), common_fingerprint("a.py", ORIGINAL).records.remove(0));
    // Compare the vectors - Purpose: Identical
    assert_eq!(first.similarity_vector, second.similarity_vector);
    // Check the lengths and version - Purpose: One hundred twenty-eight values and sixteen digits
    assert_eq!((first.similarity_vector.minhash_signature.len(), first.similarity_vector.simhash_value.len(), first.similarity_vector.similarity_version.as_str()), (128, 16, "1"));
    // Check stored values - Purpose: Guards against accidental changes of the seeds or the shingling
    assert_eq!(&first.similarity_vector.minhash_signature[..4], &[313_471_380, 221_262_281, 51_518_107, 1_166_413_171]);
    // Check the stored simhash - Purpose: Same guard
    assert_eq!(first.similarity_vector.simhash_value, "0f2090f9792350ac");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Pairs just above and just below the threshold are near_duplicate and distinct
fn test_threshold_respected() {
    // Take two different records - Purpose: Their hashes differ
    let mut left = common_fingerprint("a.py", ORIGINAL).records.remove(0);
    // Take another - Purpose: The second record
    let mut right = common_fingerprint("b.py", "def f(a, b):\n    return a - b\n").records.remove(0);
    // Give the second record a different operation type - Purpose: Different operation types are scored by their sketches, which is what this test adjusts
    right.operation_description.operation_type = "other_operation".to_string();
    // Make the signatures agree in exactly 109 of 128 positions - Purpose: Score 0.8516, above the threshold of 0.85
    right.similarity_vector.minhash_signature = left.similarity_vector.minhash_signature.clone();
    // Loop block: change 19 positions - Purpose: Leave 109 agreeing
    for position in 0..19 { right.similarity_vector.minhash_signature[position] = left.similarity_vector.minhash_signature[position].wrapping_add(1); }
    // Make sure the trees differ - Purpose: Not a structural twin
    left.syntax_tree_hash = "sha256:left".to_string();
    // Mark the other tree hash - Purpose: Different
    right.syntax_tree_hash = "sha256:right".to_string();
    // Classify just above - Purpose: Near duplicate
    assert_eq!(matching_classify_pair(&left, &right, 0.85, "minhash").0, PairClass::NearDuplicate);
    // Change one more position - Purpose: 108 agree, score 0.84375, below the threshold
    right.similarity_vector.minhash_signature[19] = left.similarity_vector.minhash_signature[19].wrapping_add(1);
    // Classify just below - Purpose: Distinct
    assert_eq!(matching_classify_pair(&left, &right, 0.85, "minhash").0, PairClass::Distinct);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Delta degrees of freedom and interpolation drift are each named
fn test_drift_named() {
    // Fingerprint a population and a sample standardization - Purpose: Differ only in ddof
    let population = common_fingerprint("a.py", "import numpy as np\n\n\ndef f(x):\n    return (x - np.mean(x)) / np.std(x, ddof=0)\n").records.remove(0);
    // Fingerprint the sample one - Purpose: ddof one
    let sample = common_fingerprint("b.py", "import numpy as np\n\n\ndef f(x):\n    return (x - np.mean(x)) / np.std(x, ddof=1)\n").records.remove(0);
    // Compare - Purpose: Build the report
    let report = difference_compare_sides(&difference_side_from_record(&population), &difference_side_from_record(&sample), &common_settings().alias_table, "minhash");
    // Check the verdict and the named parameter - Purpose: parameter_drift naming delta_degrees_of_freedom
    assert_eq!((report.verdict.as_str(), report.parameter_differences.len(), report.parameter_differences[0].parameter_name.as_str()), ("parameter_drift", 1, "delta_degrees_of_freedom"));
    // Check the explanation - Purpose: Population against sample
    assert!(report.parameter_differences[0].drift_explanation.contains("population") && report.parameter_differences[0].drift_explanation.contains("sample"));
    // Compare bilinear and nearest resizing - Purpose: Interpolation drift
    let resize = |mode: &str| common_fingerprint("r.py", &format!("import cv2\n\n\ndef f(p):\n    return cv2.resize(p, (8, 8), interpolation=cv2.{mode})\n")).records.remove(0);
    // Build the report - Purpose: Compare
    let resize_report = difference_compare_sides(&difference_side_from_record(&resize("INTER_LINEAR")), &difference_side_from_record(&resize("INTER_NEAREST")), &common_settings().alias_table, "minhash");
    // Check it - Purpose: Named interpolation, bilinear against nearest
    assert_eq!((resize_report.verdict.as_str(), resize_report.parameter_differences[0].parameter_name.as_str(), resize_report.parameter_differences[0].left_value.as_str(), resize_report.parameter_differences[0].right_value.as_str()), ("parameter_drift", "interpolation", "bilinear", "nearest"));
    // Compare a record with itself - Purpose: identical
    assert_eq!(difference_compare_sides(&difference_side_from_record(&population), &difference_side_from_record(&population), &common_settings().alias_table, "minhash").verdict, "identical");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The scan and the diff command report the same score for the same pair, which was a defect before
fn test_scan_and_diff_scores_agree() {
    // Fingerprint a population standardization - Purpose: One side of the pair
    let population = common_fingerprint("a.py", "import numpy as np\n\n\ndef f(x):\n    return (x - np.mean(x)) / np.std(x, ddof=0)\n").records.remove(0);
    // Fingerprint a sample standardization - Purpose: The other side, differing only in one setting
    let sample = common_fingerprint("b.py", "import numpy as np\n\n\ndef f(x):\n    return (x - np.mean(x)) / np.std(x, ddof=1)\n").records.remove(0);
    // Ask the diff command's code for its score - Purpose: The reference answer
    let report = difference_compare_sides(&difference_side_from_record(&population), &difference_side_from_record(&sample), &common_settings().alias_table, "both");
    // Ask the scan's classifier for its score - Purpose: The answer that used to disagree
    let (class, score) = matching_classify_pair(&population, &sample, 0.85, "both");
    // Check that the two scores are equal and below one - Purpose: A changed setting must lower the score
    assert!(score == report.similarity_score && score < 1.0);
    // Check the class - Purpose: Still a near duplicate, since the score is above the threshold and the meanings differ
    assert_eq!(class, PairClass::NearDuplicate);
}

// Define a function called waiver_with with an owner and an expiry - Purpose: Build a waiver for the rule tests
fn waiver_with(owner: &str, expires_at: &str) -> Waiver {
    // Return the waiver - Purpose: Other fields are irrelevant to validity
    Waiver { waiver_identifier: "w".to_string(), finding_kind: None, fingerprint_identifier: None, location_pattern: None, owner: owner.to_string(), reason: String::new(), expires_at: expires_at.to_string() }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Waivers without an owner or an expiry are invalid, expired ones are void, long ones are invalid
fn test_waiver_rules() {
    // Fix today - Purpose: No dependence on the real date
    let today = CalendarDate { year: 2026, month: 12, day: 23 };
    // Check a good waiver - Purpose: Valid
    assert_eq!(waiver_validate(&waiver_with("team", "2027-03-01"), today, 180), WaiverStatus::Valid);
    // Check a waiver expiring today - Purpose: Still valid, because expired means earlier than today
    assert_eq!(waiver_validate(&waiver_with("team", "2026-12-23"), today, 180), WaiverStatus::Valid);
    // Check yesterday - Purpose: Expired
    assert_eq!(waiver_validate(&waiver_with("team", "2026-12-22"), today, 180), WaiverStatus::Expired);
    // Check no owner - Purpose: Invalid
    assert!(matches!(waiver_validate(&waiver_with("", "2027-01-01"), today, 180), WaiverStatus::Invalid(_)));
    // Check no expiry - Purpose: Invalid
    assert!(matches!(waiver_validate(&waiver_with("team", ""), today, 180), WaiverStatus::Invalid(_)));
    // Check an expiry beyond 180 days - Purpose: Invalid
    assert!(matches!(waiver_validate(&waiver_with("team", "2027-12-31"), today, 180), WaiverStatus::Invalid(_)));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: eval, unreadable Python, oversized files, bad encodings and unsupported files are all reported
fn test_unparseable_operations_are_reported() {
    // Fingerprint an eval block - Purpose: Must warn with its line
    let eval = common_fingerprint("a.py", "def f(text):\n    value = eval(text)\n    return value\n");
    // Check the warning - Purpose: dynamic_reflection at line two, and no record
    assert_eq!((eval.records.len(), eval.warnings[0].warning_code.as_str(), eval.warnings[0].source_location.as_ref().unwrap().start_line), (0, "dynamic_reflection", 2));
    // Fingerprint Python two syntax - Purpose: Reported as unparseable
    assert_eq!(common_fingerprint("a.py", "print 'hello'\n").warnings[0].warning_code, "unparseable_operation");
    // Fingerprint broken SQL - Purpose: Reported as unparseable
    assert_eq!(common_fingerprint("a.sql", "SELECT {{ column }} FROM (").warnings[0].warning_code, "unparseable_operation");
    // Fingerprint an unsupported file - Purpose: unsupported_language
    assert_eq!(common_fingerprint("a.txt", "hello").warnings[0].warning_code, "unsupported_language");
    // Fingerprint invalid UTF-8 - Purpose: encoding_error
    let storage = operation_fingerprint::storage_adapter::MemoryStorage::default();
    // Create a clock - Purpose: Services need one
    let clock = operation_fingerprint::clock::FixedClock(CalendarDate { year: 2026, month: 12, day: 23 });
    // Create the services - Purpose: Bundle
    let services = operation_fingerprint::fingerprinting::Services { storage: &storage, clock: &clock };
    // Run on bytes that are not UTF-8 - Purpose: The check
    let result = operation_fingerprint::fingerprinting::fingerprinting_fingerprint_bytes("a.py", &[0xff, 0xfe, 0x00], &common_settings(), &services);
    // Check the code - Purpose: encoding_error
    assert_eq!(result.warnings[0].warning_code, "encoding_error");
    // Shrink the size limit - Purpose: Trigger file_too_large
    let mut small = common_settings();
    // Set the limit - Purpose: Ten bytes
    small.maximum_file_bytes = 10;
    // Run on a larger file - Purpose: The check
    let large = operation_fingerprint::fingerprinting::fingerprinting_fingerprint_bytes("a.py", b"def f(x):\n    return x\n", &small, &services);
    // Check the code - Purpose: file_too_large
    assert_eq!(large.warnings[0].warning_code, "file_too_large");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Modern Python syntax is read without warnings
fn test_python_syntax_is_read() {
    // Define a function using f-strings, decorators, lambdas and star arguments - Purpose: Cover the edge cases of the Refinement document
    let text = "import functools\n\n\n@functools.cache\ndef f(*values, **options):\n    scale = lambda item: item * 2\n    label = f\"total {sum(values)}\"\n    return [scale(item) for item in values if item > 0], label\n";
    // Fingerprint it - Purpose: Run the pipeline
    let result = common_fingerprint("a.py", text);
    // Check there are no warnings - Purpose: Fully understood
    assert_eq!((result.records.len(), result.warnings.len()), (1, 0));
    // Check an empty file and a comment-only file - Purpose: Nothing to find, nothing to warn about
    assert_eq!((common_fingerprint("a.py", "").records.len(), common_fingerprint("a.py", "# only a comment\n").warnings.len()), (0, 0));
    // Check a byte-order mark - Purpose: Ignored
    assert_eq!(common_hash("\u{feff}def f(x):\n    return x + 1\n"), common_hash("def f(x):\n    return x + 1\n"));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The starter alias table is valid and conflicts are refused
fn test_alias_table_rules() {
    // Load the starter table - Purpose: Must be valid
    let table = alias_table_starter();
    // Count the operation types - Purpose: Eight starter operation types
    let types: std::collections::BTreeSet<&str> = table.entries.iter().map(|entry| entry.operation_type.as_str()).collect();
    // Check the count - Purpose: Eight
    assert_eq!(types.len(), 8);
    // Build a table with a repeated library name - Purpose: Must be refused
    let text = "{\"alias_table_version\": \"x\", \"entries\": [{\"library_name\": \"a.b\", \"operation_type\": \"t\", \"modality\": \"tabular\", \"state_mode\": \"stateless\"}, {\"library_name\": \"a.b\", \"operation_type\": \"u\", \"modality\": \"tabular\", \"state_mode\": \"stateless\"}]}";
    // Parse it - Purpose: The check
    let error = alias_table_parse(text).unwrap_err();
    // Check the message and kind - Purpose: alias_conflict is a configuration error with exit code two
    assert!(error.message.contains("alias_conflict") && operation_fingerprint::error_model::error_model_exit_code(error.kind) == 2);
    // Check the checker directly - Purpose: The starter table has no conflicts
    assert!(alias_table_check_conflicts(&table).is_ok());
}
