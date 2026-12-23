// Allow unused helpers - Purpose: Each test file uses only some of the shared helpers
#![allow(dead_code)]
// Import the clock types - Purpose: Fix the date in every test
use operation_fingerprint::clock::{CalendarDate, FixedClock};
// Import the settings - Purpose: Start from the real defaults
use operation_fingerprint::configuration::{configuration_defaults, Settings};
// Import the pipeline - Purpose: Fingerprint text held in memory
use operation_fingerprint::fingerprinting::{fingerprinting_fingerprint_bytes, FileResult, Services};
// Import the fake storage - Purpose: Tests never touch the disk unless they mean to
use operation_fingerprint::storage_adapter::MemoryStorage;

// Define a function called common_settings - Purpose: Provide defaults with the current date fixed so no test depends on the real day
pub fn common_settings() -> Settings {
    // Start from the defaults - Purpose: Test the real configuration
    let mut settings = configuration_defaults();
    // Fix the date - Purpose: Waiver rules depend on it
    settings.current_date = Some("2026-12-23".to_string());
    // Return the settings - Purpose: Hand them to the test
    settings
}

// Define a function called common_fingerprint with a location and text - Purpose: Fingerprint source text without a disk
pub fn common_fingerprint(location: &str, text: &str) -> FileResult {
    // Create the fake storage - Purpose: The pipeline needs a storage object even when given bytes
    let storage = MemoryStorage::default();
    // Create the fixed clock - Purpose: Deterministic dates
    let clock = FixedClock(CalendarDate { year: 2026, month: 12, day: 23 });
    // Create the services - Purpose: Bundle the boundaries
    let services = Services { storage: &storage, clock: &clock };
    // Fingerprint the bytes - Purpose: The call under test
    fingerprinting_fingerprint_bytes(location, text.as_bytes(), &common_settings(), &services)
}

// Define a function called common_hash with Python text - Purpose: Return the specification hash of the only operation in the text
pub fn common_hash(text: &str) -> String {
    // Fingerprint the text - Purpose: Run the pipeline
    let result = common_fingerprint("case.py", text);
    // Check there is exactly one record - Purpose: Fail loudly when the text was not understood
    assert_eq!(result.records.len(), 1, "warnings: {:?}", result.warnings);
    // Return the hash - Purpose: Hand it to the test
    result.records[0].specification_hash.clone()
}

// Define a function called common_tree_hash with Python text - Purpose: Return the syntax tree hash of the only operation in the text
pub fn common_tree_hash(text: &str) -> String {
    // Fingerprint the text - Purpose: Run the pipeline
    let result = common_fingerprint("case.py", text);
    // Check there is exactly one record - Purpose: Fail loudly when the text was not understood
    assert_eq!(result.records.len(), 1, "warnings: {:?}", result.warnings);
    // Return the hash - Purpose: Hand it to the test
    result.records[0].syntax_tree_hash.clone()
}
