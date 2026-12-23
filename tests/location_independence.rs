// Import the clock - Purpose: Fix the date so the scan does not depend on the real day
use operation_fingerprint::clock::{CalendarDate, FixedClock};
// Import the program entry - Purpose: Run the real command line code
use operation_fingerprint::command_line::command_line_execute;
// Import the local storage - Purpose: Read the committed example files
use operation_fingerprint::storage_adapter::LocalStorage;

// Define a function called copy_inputs with a destination folder - Purpose: Make a copy of the example files under a different root name
fn copy_inputs(destination: &std::path::Path) {
    // Create the destination folder - Purpose: The copy needs somewhere to live
    std::fs::create_dir_all(destination).unwrap();
    // Loop block: for each example file, copy it - Purpose: The copy must hold the same bytes
    for entry in std::fs::read_dir("conformance/inputs").unwrap() {
        // Unwrap the entry - Purpose: Read its path
        let path = entry.unwrap().path();
        // Conditional block: copy plain files only - Purpose: The example folder holds no subfolders
        if path.is_file() { std::fs::copy(&path, destination.join(path.file_name().unwrap())).unwrap(); }
    }
}

// Define a function called scan_identifiers with a root - Purpose: Return every finding identifier and kind of a scan in report order
fn scan_identifiers(root: &str) -> Vec<(String, String)> {
    // Build the arguments - Purpose: A JSON scan with a fixed date
    let arguments: Vec<String> = ["operation_fingerprint", "scan_repository", root, "--output_format", "json", "--log_level", "error", "--current_date", "2026-12-23"].iter().map(|text| text.to_string()).collect();
    // Create the capture buffers - Purpose: Mock output streams
    let (mut standard_output, mut standard_error) = (Vec::new(), Vec::new());
    // Run the scan - Purpose: Produce the report
    command_line_execute(&arguments, &LocalStorage, &FixedClock(CalendarDate { year: 2026, month: 12, day: 23 }), &mut standard_output, &mut standard_error);
    // Parse the report - Purpose: Read the findings
    let report: serde_json::Value = serde_json::from_slice(&standard_output).unwrap();
    // Return the identifier and kind of each finding - Purpose: The values that must not depend on the root
    report["findings"].as_array().unwrap().iter().map(|finding| (finding["finding_identifier"].as_str().unwrap().to_string(), finding["finding_kind"].as_str().unwrap().to_string())).collect()
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: The same files scanned under two different root names give the same finding identifiers in the same order, which was a defect before
fn test_finding_identifiers_do_not_depend_on_the_scan_root() {
    // Choose a scratch folder - Purpose: Keep the copies out of the repository
    let base = std::env::temp_dir().join(format!("operation_fingerprint_location_independence_{}", std::process::id()));
    // Make the first copy - Purpose: One root name
    copy_inputs(&base.join("first_root").join("inputs"));
    // Make the second copy - Purpose: A different root name and depth
    copy_inputs(&base.join("second_root"));
    // Scan both - Purpose: Compare the identifiers
    let first = scan_identifiers(base.join("first_root").join("inputs").to_str().unwrap());
    // Scan the second copy - Purpose: The other root
    let second = scan_identifiers(base.join("second_root").to_str().unwrap());
    // Remove the copies - Purpose: Leave no files behind
    std::fs::remove_dir_all(&base).unwrap();
    // Check that findings exist - Purpose: An empty comparison proves nothing
    assert!(first.len() >= 5, "the example folder must produce findings");
    // Check the two lists are equal - Purpose: Identifiers and order must not depend on the root
    assert_eq!(first, second);
}
