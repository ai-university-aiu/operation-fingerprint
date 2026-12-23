// Import the clock - Purpose: Fix the date for every case
use operation_fingerprint::clock::{CalendarDate, FixedClock};
// Import the program entry - Purpose: Replay each case through the real command line code
use operation_fingerprint::command_line::command_line_execute;
// Import the local storage - Purpose: Cases read the committed example files
use operation_fingerprint::storage_adapter::LocalStorage;

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Every conformance case reproduces its expected output byte for byte and its expected exit code
fn test_conformance_suite_replays_byte_for_byte() {
    // List the case folders in sorted order - Purpose: Deterministic replay
    let mut cases: Vec<std::path::PathBuf> = std::fs::read_dir("conformance/cases").unwrap().map(|entry| entry.unwrap().path()).collect();
    // Sort them - Purpose: Stable order
    cases.sort();
    // Check there are cases - Purpose: An empty suite proves nothing
    assert!(cases.len() >= 20, "the conformance suite must hold at least twenty cases");
    // Loop block: for each case, replay it - Purpose: The whole suite
    for case in &cases {
        // Read the arguments, one per line - Purpose: The recorded command line
        let arguments: Vec<String> = std::iter::once("operation_fingerprint".to_string()).chain(std::fs::read_to_string(case.join("arguments.txt")).unwrap().lines().map(|line| line.to_string())).collect();
        // Read the expected bytes and code - Purpose: The recorded answer
        let expected = std::fs::read(case.join("expected_output.txt")).unwrap();
        // Read the expected exit code - Purpose: The recorded status
        let expected_code: i32 = std::fs::read_to_string(case.join("expected_exit_code.txt")).unwrap().trim().parse().unwrap();
        // Create the capture buffers - Purpose: Mock streams
        let (mut standard_output, mut standard_error) = (Vec::new(), Vec::new());
        // Run twice - Purpose: Output must also be identical across runs
        let first_code = command_line_execute(&arguments, &LocalStorage, &FixedClock(CalendarDate { year: 2026, month: 12, day: 23 }), &mut standard_output, &mut standard_error);
        // Run again into a second buffer - Purpose: Reproducibility
        let mut second_output = Vec::new();
        // Replay - Purpose: The second run
        command_line_execute(&arguments, &LocalStorage, &FixedClock(CalendarDate { year: 2026, month: 12, day: 23 }), &mut second_output, &mut Vec::new());
        // Compare the bytes - Purpose: Byte-exact
        assert_eq!(String::from_utf8_lossy(&standard_output), String::from_utf8_lossy(&expected), "output of case {}", case.display());
        // Compare the exit code - Purpose: As recorded
        assert_eq!(first_code, expected_code, "exit code of case {}", case.display());
        // Compare the two runs - Purpose: Identical
        assert_eq!(standard_output, second_output, "reproducibility of case {}", case.display());
    }
}
