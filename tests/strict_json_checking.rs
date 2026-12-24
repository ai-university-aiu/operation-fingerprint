// Import the strict checker - Purpose: The unit under test
use operation_fingerprint::strict_json_checking::strict_json_checking_check_bytes;
// Import the clock types - Purpose: Fix the date in every run
use operation_fingerprint::clock::{CalendarDate, FixedClock};
// Import the command line entry - Purpose: Drive every entry point the way a person does
use operation_fingerprint::command_line::command_line_execute;
// Import the waiver reader - Purpose: Check a direct entry point
use operation_fingerprint::waiver::waiver_parse_file;
// Import the alias table reader - Purpose: Check a direct entry point
use operation_fingerprint::alias_table::alias_table_parse;
// Import the fake storage - Purpose: No disk is touched
use operation_fingerprint::storage_adapter::MemoryStorage;
// Import the property testing tools - Purpose: Generate many valid documents
use proptest::prelude::*;

// Name a document that is valid for each entry point - Purpose: Prove a distinct-key document is still accepted
const VALID_ALIAS_TABLE: &str = include_str!("../alias_tables/starter_alias_table.json");
// Name one source file - Purpose: Scan and diff need something to read
const SOURCE: &str = "def f(x):\n    return x * 2 + 1\n";

// Define a function called run_command with arguments and stored files - Purpose: Run the whole program against the fake storage and capture the streams
fn run_command(arguments: &[&str], files: &[(&str, &str)]) -> (i32, String, String) {
    // Create the fake storage - Purpose: No disk is touched
    let storage = MemoryStorage::default();
    // Store the files - Purpose: Inputs for the command
    for (location, text) in files { storage.files.borrow_mut().insert(location.to_string(), text.as_bytes().to_vec()); }
    // Create the fixed clock - Purpose: Deterministic dates
    let clock = FixedClock(CalendarDate { year: 2026, month: 12, day: 23 });
    // Create the capture buffers - Purpose: Mock output streams
    let (mut standard_output, mut standard_error) = (Vec::new(), Vec::new());
    // Build the full argument list - Purpose: Program name first
    let argv: Vec<String> = std::iter::once("operation_fingerprint").chain(arguments.iter().copied()).chain(["--log_level", "error", "--current_date", "2026-12-23"]).map(|text| text.to_string()).collect();
    // Run - Purpose: The call under test
    let code = command_line_execute(&argv, &storage, &clock, &mut standard_output, &mut standard_error);
    // Return everything - Purpose: Hand it to the test
    (code, String::from_utf8_lossy(&standard_output).to_string(), String::from_utf8_lossy(&standard_error).to_string())
}

// Define a function called run_entry_point with an entry point number and a document - Purpose: Feed the same document to each of the six entry points that read outside JSON
fn run_entry_point(entry_point: usize, document: &str) -> (i32, String, String) {
    // Choose the entry point - Purpose: Each one reads the document in its own way
    match entry_point {
        // Validate manifest command - Purpose: A document named on the command line
        0 => run_command(&["validate_manifest", "d.json"], &[("d.json", document)]),
        // Diff command with a JSON side - Purpose: Manifests and descriptions as comparison sides
        1 => run_command(&["diff", "d.json", "s.py"], &[("d.json", document), ("s.py", SOURCE)]),
        // Baseline manifest of a scan - Purpose: An earlier manifest read back from storage
        2 => run_command(&["scan_repository", "repository", "--baseline_manifest", "d.json"], &[("repository/s.py", SOURCE), ("d.json", document)]),
        // Configuration file - Purpose: Settings from a file
        3 => run_command(&["hash", "s.py", "--configuration", "d.json"], &[("s.py", SOURCE), ("d.json", document)]),
        // Waiver file - Purpose: Known duplicates from a file
        4 => run_command(&["hash", "s.py", "--waiver_file", "d.json"], &[("s.py", SOURCE), ("d.json", document)]),
        // Alias table - Purpose: Extra library names from a file
        _ => run_command(&["hash", "s.py", "--alias_table", "d.json"], &[("s.py", SOURCE), ("d.json", document)]),
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Every entry point refuses a repeated key at the top level, in a nested object, in an object inside an array and in an escaped spelling
fn test_every_entry_point_refuses_repeated_keys() {
    // Loop block: for each entry point - Purpose: All six must behave the same
    for entry_point in 0..6 {
        // Loop block: for each document with a repeated key and the key it names - Purpose: Cover the four placements
        for (document, key) in [("{\"a\": 1, \"a\": 2}", "a"), ("{\"x\": {\"b\": 1, \"b\": 2}}", "b"), ("{\"x\": [1, {\"c\": 1, \"c\": 2}]}", "c"), ("{\"a\": 1, \"\\u0061\": 2}", "a")] {
            // Run the entry point - Purpose: The call under test
            let (code, output, message) = run_entry_point(entry_point, document);
            // Check the exit code and the empty output - Purpose: A refusal is a configuration or schema error with no partial output
            assert!(code == 2 && output.is_empty(), "entry {entry_point} {document}: {code} {output}");
            // Check the message names the key, the line and the column - Purpose: The person can find the mistake
            assert!(message.contains(&format!("repeated key \"{key}\"")) && message.contains("line 1 column"), "entry {entry_point} {document}: {message}");
        }
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The same key in two different objects is allowed everywhere, and malformed JSON keeps its original error
fn test_other_documents_are_not_refused_for_repeats() {
    // Loop block: for each entry point - Purpose: All six
    for entry_point in 0..6 {
        // Run with the same key in two objects - Purpose: Allowed by the rule
        let (_, _, allowed) = run_entry_point(entry_point, "{\"x\": {\"a\": 1}, \"y\": {\"a\": 2}, \"z\": [{\"a\": 1}, {\"a\": 2}]}");
        // Check there is no repeated key complaint - Purpose: Only the original schema complaint, if any
        assert!(!allowed.contains("repeated key"), "entry {entry_point}: {allowed}");
        // Run with malformed JSON that also repeats a key - Purpose: Malformed input keeps its original error
        let (code, _, malformed) = run_entry_point(entry_point, "{\"a\": 1, \"a\": ");
        // Compute the original serde error text - Purpose: The untyped readers must still carry it unchanged
        let original = serde_json::from_slice::<serde_json::Value>(b"{\"a\": 1, \"a\": ").unwrap_err().to_string();
        // Check the exit code and that nothing about a repeat is said - Purpose: Unchanged behavior
        assert!(code == 2 && !malformed.contains("repeated key"), "entry {entry_point}: {malformed}");
        // Conditional block: the three entry points that read an untyped value - Purpose: Their original text is exactly the serde one
        if entry_point < 3 { assert!(malformed.contains(&original), "entry {entry_point}: {malformed}"); }
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Valid documents with distinct keys still work at the entry points that can succeed
fn test_distinct_key_documents_are_still_accepted() {
    // Validate the starter alias table - Purpose: A real document with many nested objects
    let (code, output, _) = run_command(&["validate_manifest", "d.json"], &[("d.json", VALID_ALIAS_TABLE)]);
    // Check the output is the unchanged success line - Purpose: Byte-identical output
    assert!(code == 0 && output == "{\"schema_name\": \"alias_table\", \"valid\": true}\n", "{output}");
    // Run with a valid configuration file - Purpose: Settings still apply
    assert_eq!(run_entry_point(3, "{\"threshold\": 0.9}").0, 0);
    // Run with a valid waiver file - Purpose: An empty list is valid
    assert_eq!(run_entry_point(4, "{\"waivers\": []}").0, 0);
    // Run with a valid alias table - Purpose: The starter table extends itself with nothing new
    assert_eq!(run_entry_point(5, "{\"alias_table_version\": \"x\", \"entries\": []}").0, 0);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The two direct text entry points refuse repeats with their own error kinds
fn test_direct_readers_refuse_repeated_keys() {
    // Read a waiver file with a repeat - Purpose: Schema error
    let waiver = waiver_parse_file("{\"waivers\": [], \"waivers\": []}").unwrap_err();
    // Check kind and message - Purpose: Same category as other refusals from that reader
    assert!(waiver.message.contains("repeated key \"waivers\"") && waiver.message.contains("line 1"));
    // Read an alias table with a repeat - Purpose: Configuration error
    let table = alias_table_parse("{\"entries\": [], \"entries\": []}").unwrap_err();
    // Check the message - Purpose: Names the key
    assert!(table.message.contains("repeated key \"entries\""));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The checker passes malformed text through, reports the position of a repeat, and compares decoded keys
fn test_checker_directly() {
    // Check malformed text passes - Purpose: The original parser reports its own error
    assert!(strict_json_checking_check_bytes(b"{\"a\": 1, \"a\": ").is_ok());
    // Check a repeat followed by a syntax error passes - Purpose: Malformed input keeps its original error
    assert!(strict_json_checking_check_bytes(b"{\"a\": 1, \"a\": 2, ").is_ok());
    // Check an empty document passes - Purpose: Not this checker's business
    assert!(strict_json_checking_check_bytes(b"").is_ok());
    // Check scalars and empty containers pass - Purpose: No objects with keys
    assert!(strict_json_checking_check_bytes(b"[1, \"a\", null, true, 2.5, {}, []]").is_ok());
    // Check the position and key of a repeat - Purpose: Line and column are reported
    let message = strict_json_checking_check_bytes(b"{\n  \"k\": 1,\n  \"k\": 2\n}").unwrap_err();
    // Check the text - Purpose: Names the key and the line
    assert!(message.contains("repeated key \"k\"") && message.contains("line 3"), "{message}");
    // Check the message never holds more than the key - Purpose: No file content leaks
    assert!(!message.contains("2"), "{message}");
}

// Define a function called json_values - Purpose: Generate valid JSON documents whose objects always have distinct keys
fn json_values() -> impl Strategy<Value = serde_json::Value> {
    // Build leaves - Purpose: Every scalar kind
    let leaf = prop_oneof![Just(serde_json::Value::Null), any::<bool>().prop_map(serde_json::Value::from), any::<i32>().prop_map(serde_json::Value::from), "[a-z\\u{e9}\\u{4e2d}]{0,6}".prop_map(serde_json::Value::from)];
    // Build containers - Purpose: Arrays and objects nested several levels, with a small key alphabet so collisions across objects are common
    leaf.prop_recursive(4, 40, 6, |inner| prop_oneof![prop::collection::vec(inner.clone(), 0..5).prop_map(serde_json::Value::Array), prop::collection::btree_map("[ab]{1,2}", inner, 0..5).prop_map(|map| serde_json::Value::Object(map.into_iter().collect()))])
}

// Define the property tests - Purpose: Check the rule over generated documents
proptest! {
    // Configure the number of cases - Purpose: Enough variety, quick to run
    #![proptest_config(ProptestConfig::with_cases(128))]

    // Mark as a property - Purpose: Any document with distinct keys passes and parses to the same value
    #[test]
    // Define the property - Purpose: Compact and pretty spellings both pass
    fn property_distinct_keys_pass_and_parse_the_same(value in json_values()) {
        // Loop block: for both spellings - Purpose: Whitespace must not matter
        for text in [serde_json::to_string(&value).unwrap(), serde_json::to_string_pretty(&value).unwrap()] {
            // Check the checker accepts it - Purpose: No false refusals
            prop_assert!(strict_json_checking_check_bytes(text.as_bytes()).is_ok());
            // Parse it the way the tool does - Purpose: Unchanged parsing
            let parsed: serde_json::Value = serde_json::from_slice(text.as_bytes()).unwrap();
            // Check the value is the same - Purpose: Output identical to before
            prop_assert_eq!(parsed, value.clone());
        }
    }
}
