// Declare the shared helpers - Purpose: Reuse the fixed settings
mod common;
// Import the clock types - Purpose: Inject dates
use operation_fingerprint::clock::{CalendarDate, Clock, FixedClock};
// Import the command line entry - Purpose: Check exit codes by situation
use operation_fingerprint::command_line::command_line_execute;
// Import the error model - Purpose: Check the mapping tables
use operation_fingerprint::error_model::{error_model_exit_code, error_model_web_status, ErrorKind};
// Import the pipeline - Purpose: Check what it asks of storage
use operation_fingerprint::fingerprinting::{fingerprinting_fingerprint_file, Services};
// Import the report writer - Purpose: Check where output goes
use operation_fingerprint::report_writer::report_writer_emit;
// Import storage - Purpose: The fake and the local adapter
use operation_fingerprint::storage_adapter::{LocalStorage, MemoryStorage, StorageAdapter};

// Define a function called run_command with arguments and stored files - Purpose: Run the whole program against the fake storage and capture its streams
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
    let argv: Vec<String> = std::iter::once("operation_fingerprint").chain(arguments.iter().copied()).map(|text| text.to_string()).collect();
    // Run - Purpose: The call under test
    let code = command_line_execute(&argv, &storage, &clock, &mut standard_output, &mut standard_error);
    // Return everything - Purpose: Hand it to the test
    (code, String::from_utf8_lossy(&standard_output).to_string(), String::from_utf8_lossy(&standard_error).to_string())
}

// Name two good Python files - Purpose: Reused by several situations
const SCALER: &str = "from sklearn.preprocessing import StandardScaler\n\n\ndef f(x):\n    return StandardScaler().fit_transform(x)\n";
// Name a copy of it - Purpose: An exact duplicate under other names
const SCALER_COPY: &str = "from sklearn.preprocessing import StandardScaler as S\n\n\ndef g(y):\n    return S().fit_transform(y)\n";

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The pipeline asks storage for exactly the location it was given and nothing else
fn test_storage_adapter_calls() {
    // Create the fake storage with one file - Purpose: The only file that may be read
    let storage = MemoryStorage::default();
    // Store it - Purpose: Provide content
    storage.files.borrow_mut().insert("only.py".to_string(), SCALER.as_bytes().to_vec());
    // Create the clock - Purpose: Services need one
    let clock = FixedClock(CalendarDate { year: 2026, month: 12, day: 23 });
    // Create the services - Purpose: Bundle
    let services = Services { storage: &storage, clock: &clock };
    // Fingerprint the file - Purpose: The call under test
    let result = fingerprinting_fingerprint_file("only.py", &common::common_settings(), &services).unwrap();
    // Check the conversation - Purpose: One read of that location and nothing more
    assert_eq!(*storage.calls.borrow(), vec!["read only.py".to_string()]);
    // Check the result - Purpose: One record
    assert_eq!(result.records.len(), 1);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Output goes to the named location through the adapter, or to standard output, never both
fn test_output_goes_where_named() {
    // Create the fake storage - Purpose: Capture writes
    let storage = MemoryStorage::default();
    // Create the capture buffer - Purpose: Mock standard output
    let mut standard_output = Vec::new();
    // Emit to a location - Purpose: The call under test
    report_writer_emit("hello", Some("result.json"), &storage, &mut standard_output).unwrap();
    // Check the conversation - Purpose: Exactly one write, nothing on the screen
    assert_eq!((storage.calls.borrow().clone(), standard_output.len()), (vec!["write result.json".to_string()], 0));
    // Emit without a location - Purpose: The default destination
    report_writer_emit("hello", None, &storage, &mut standard_output).unwrap();
    // Check the screen and that no new write happened - Purpose: Only standard output changed
    assert_eq!((standard_output.as_slice(), storage.calls.borrow().len()), (b"hello".as_slice(), 1));
}

// Define a clock that counts how often it is asked - Purpose: A hand-written mock of the clock trait
struct CountingClock { asked: std::cell::Cell<u32>, date: CalendarDate }

// Implement the clock for the mock - Purpose: Record each question
impl Clock for CountingClock {
    // Define the function - Purpose: Satisfy the trait
    fn clock_today(&self) -> CalendarDate {
        // Count the question - Purpose: Tests check the conversation
        self.asked.set(self.asked.get() + 1);
        // Answer - Purpose: The chosen date
        self.date
    }
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Waiver expiry is decided by the injected clock, so no test depends on the real date
fn test_clock_is_injected() {
    // Define a duplicate carrying a waiver that expires on the first of March - Purpose: Valid or expired depending on the clock
    let waived = "# operation_fingerprint:allow_duplicate owner=team expires_at=2027-03-01\ndef f(x):\n    return x * 2 + 1\n";
    // Create the fake storage - Purpose: Provide the file
    let storage = MemoryStorage::default();
    // Store it - Purpose: Content
    storage.files.borrow_mut().insert("w.py".to_string(), waived.as_bytes().to_vec());
    // Create a clock set before the expiry - Purpose: The waiver applies
    let early = CountingClock { asked: std::cell::Cell::new(0), date: CalendarDate { year: 2027, month: 1, day: 1 } };
    // Fingerprint with no date override - Purpose: The clock decides
    let mut settings = common::common_settings();
    // Remove the override - Purpose: Force the clock to be asked
    settings.current_date = None;
    // Run - Purpose: The call under test
    let result = fingerprinting_fingerprint_file("w.py", &settings, &Services { storage: &storage, clock: &early }).unwrap();
    // Check the waiver applied and the clock was asked once - Purpose: The conversation
    assert_eq!((result.records[0].waivers.len(), early.asked.get()), (1, 1));
    // Create a clock after the expiry - Purpose: The waiver is void
    let late = CountingClock { asked: std::cell::Cell::new(0), date: CalendarDate { year: 2027, month: 3, day: 2 } };
    // Run again - Purpose: Same file, later date
    let result = fingerprinting_fingerprint_file("w.py", &settings, &Services { storage: &storage, clock: &late }).unwrap();
    // Check the waiver stopped waiving and an expired warning exists - Purpose: Expired waivers are void
    assert_eq!((result.records[0].waivers.len(), result.records[0].warnings.iter().filter(|warning| warning.warning_code == "expired_waiver").count()), (0, 1));
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Each exit code arises in exactly its stated situations
fn test_exit_codes_by_situation() {
    // Define the shared files - Purpose: Inputs for the situations
    let files = [("a.py", SCALER), ("b.py", SCALER_COPY), ("eval.py", "def f(t):\n    return eval(t)\n"), ("bad_configuration.json", "{\"thresold\": 0.5}"), ("conflict.json", "{\"alias_table_version\": \"x\", \"entries\": [{\"library_name\": \"sklearn.preprocessing.StandardScaler\", \"operation_type\": \"t\", \"modality\": \"tabular\", \"state_mode\": \"stateless\"}]}"), ("manifest.json", "{\"nonsense\": true}")];
    // Check success - Purpose: Exit code zero
    assert_eq!(run_command(&["hash", "a.py", "--log_level", "error"], &files).0, 0);
    // Check an escalated warning - Purpose: Exit code one
    assert_eq!(run_command(&["hash", "eval.py", "--fail_on_unparseable", "--log_level", "error"], &files).0, 1);
    // Check an unwatched warning without the option - Purpose: Still zero
    assert_eq!(run_command(&["hash", "eval.py", "--log_level", "error"], &files).0, 0);
    // Check a missing file - Purpose: Exit code three
    assert_eq!(run_command(&["hash", "missing.py", "--log_level", "error"], &files).0, 3);
    // Check a cloud location - Purpose: Exit code three, never guessing
    assert_eq!(run_command(&["hash", "gs://bucket/a.py", "--log_level", "error"], &files).0, 3);
    // Check a usage error - Purpose: Exit code two
    assert_eq!(run_command(&["hash", "--no_such_option", "--log_level", "error"], &files).0, 2);
    // Check a bad configuration file - Purpose: Exit code two
    assert_eq!(run_command(&["hash", "a.py", "--configuration", "bad_configuration.json", "--log_level", "error"], &files).0, 2);
    // Check an alias conflict - Purpose: Exit code two
    assert_eq!(run_command(&["hash", "a.py", "--alias_table", "conflict.json", "--log_level", "error"], &files).0, 2);
    // Check diff verdicts - Purpose: Zero for equivalent, one otherwise
    assert_eq!(run_command(&["diff", "a.py", "b.py", "--log_level", "error"], &files).0, 0);
    // Check a side with no operation - Purpose: Comparison needs exactly one operation per side, so exit code two
    assert_eq!(run_command(&["diff", "a.py", "eval.py", "--log_level", "error"], &files).0, 2);
    // Check an invalid document - Purpose: Exit code two
    assert_eq!(run_command(&["validate_manifest", "manifest.json", "--log_level", "error"], &files).0, 2);
    // Check the serve command - Purpose: Not built, exit code two with a clear message
    let (code, _, message) = run_command(&["serve", "--log_level", "error"], &files);
    // Check both - Purpose: Honest refusal
    assert!(code == 2 && message.contains("not built"));
    // Check the error model tables - Purpose: Exit codes and web statuses follow the Specification
    assert_eq!([ErrorKind::ConfigurationError, ErrorKind::SchemaError, ErrorKind::InputError, ErrorKind::LocationError, ErrorKind::InternalError].map(error_model_exit_code), [2, 2, 3, 3, 4]);
    // Check the web statuses - Purpose: Client, not found, server
    assert_eq!([ErrorKind::SchemaError, ErrorKind::LocationError, ErrorKind::InternalError].map(error_model_web_status), [400, 404, 500]);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The scan gate fails only on unwaived findings of the chosen kinds
fn test_scan_gate_exit_codes() {
    // Define the repository files - Purpose: A duplicate pair
    let files = [("repository/a.py", SCALER), ("repository/b.py", SCALER_COPY)];
    // Scan with no gate - Purpose: Findings never fail by themselves
    assert_eq!(run_command(&["scan_repository", "repository", "--log_level", "error"], &files).0, 0);
    // Scan with the exact gate - Purpose: Exit code one
    assert_eq!(run_command(&["scan_repository", "repository", "--fail_on_exact_duplicate", "--log_level", "error"], &files).0, 1);
    // Scan with the near gate - Purpose: Also fails on exact duplicates
    assert_eq!(run_command(&["scan_repository", "repository", "--fail_on_near_duplicate", "--log_level", "error"], &files).0, 1);
    // Scan with a waiver on the copy - Purpose: The gate passes
    let waived = "from sklearn.preprocessing import StandardScaler as S\n\n\n# operation_fingerprint:allow_duplicate owner=team expires_at=2027-01-31\ndef g(y):\n    return S().fit_transform(y)\n";
    // Run - Purpose: The call under test
    let (code, output, _) = run_command(&["scan_repository", "repository", "--fail_on_exact_duplicate", "--log_level", "error", "--output_format", "text"], &[("repository/a.py", SCALER), ("repository/b.py", waived)]);
    // Check the exit code and that the waived finding stays visible - Purpose: Never deleted
    assert!(code == 0 && output.contains("(waived)"), "{output}");
    // Scan a missing folder - Purpose: Exit code three
    assert_eq!(run_command(&["scan_repository", "nowhere", "--log_level", "error"], &files).0, 3);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Cloud addresses are refused by the local adapter with exit code three, never guessed at
fn test_cloud_locations_are_refused_honestly() {
    // Loop block: for each cloud form, try to read it - Purpose: All three are not built
    for location in ["gs://bucket/a.py", "s3://bucket/a.py", "abfss://container/a.py"] {
        // Read through the local adapter - Purpose: The call under test
        let error = LocalStorage.storage_adapter_read_bytes(location).unwrap_err();
        // Check the kind and the message - Purpose: Location error naming the problem
        assert!(error.kind == ErrorKind::LocationError && error.message.contains("no cloud adapter"));
    }
}
