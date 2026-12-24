// Import the strict JSON checker - Purpose: Refuse a repeated key before the document is read
use crate::strict_json_checking::strict_json_checking_check_text;
// Import the serde traits - Purpose: Read the waiver file as JSON
use serde::{Deserialize, Serialize};
// Import the calendar helpers - Purpose: Check expiry dates against an injected date
use crate::clock::{clock_days_from_date, clock_parse_date, CalendarDate};
// Import the error helpers - Purpose: Report a malformed waiver file as a schema error
use crate::error_model::{error_model_schema, Outcome};
// Import the record types - Purpose: Mark records and report warnings
use crate::fingerprint_record::{fingerprint_record_warning, FingerprintRecord, WarningRecord};
// Import the glob matcher - Purpose: Match location patterns
use crate::location::location_glob_match;

// Name the source comment marker - Purpose: The exact text from the Specification
pub const WAIVER_MARKER: &str = "operation_fingerprint:allow_duplicate";

// Derive the usual traits for a waiver - Purpose: Allow copying and JSON conversion
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
// Define the structure called Waiver - Purpose: Allow one known duplicate to pass the gate
pub struct Waiver {
    // Field holding the identifier - Purpose: Name the waiver in reports
    pub waiver_identifier: String,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the finding kind - Purpose: Limit the waiver to one kind of finding when given
    pub finding_kind: Option<String>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the fingerprint identifier - Purpose: Name the operation covered, when known
    pub fingerprint_identifier: Option<String>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the location pattern - Purpose: Name covered files by pattern, when no identifier is given
    pub location_pattern: Option<String>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default)]
    // Field holding the owner - Purpose: A waiver without an owner is invalid
    pub owner: String,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default)]
    // Field holding the reason - Purpose: Say why the duplicate is allowed
    pub reason: String,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default)]
    // Field holding the expiry date - Purpose: A waiver without an expiry is invalid
    pub expires_at: String,
}

// Derive the usual traits for a waiver file - Purpose: Allow JSON conversion
#[derive(Clone, Debug, Deserialize, Serialize)]
// Define the structure called WaiverFile - Purpose: Be the file named by the waiver file location
pub struct WaiverFile {
    // Field holding the waivers - Purpose: The list
    pub waivers: Vec<Waiver>,
}

// Derive the usual traits for a status - Purpose: Allow comparing in tests
#[derive(Clone, Debug, PartialEq, Eq)]
// Define the enumeration called WaiverStatus - Purpose: Say whether a waiver may be used
pub enum WaiverStatus {
    // Variant for usable waivers - Purpose: They waive what they name
    Valid,
    // Variant for malformed waivers - Purpose: They waive nothing and produce a warning
    Invalid(String),
    // Variant for expired waivers - Purpose: They are void and produce a finding
    Expired,
}

// Define a function called waiver_parse_file with a text - Purpose: Read a waiver file
pub fn waiver_parse_file(text: &str) -> Outcome<Vec<Waiver>> {
    // Refuse a repeated key - Purpose: A repeat in a waiver file is a mistake or tampering and must not be silently resolved
    strict_json_checking_check_text(text).map_err(|message| error_model_schema(&format!("the waiver file is not valid: {message}")))?;
    // Parse the JSON - Purpose: Turn text into waivers
    let file: WaiverFile = serde_json::from_str(text).map_err(|error| error_model_schema(&format!("the waiver file is not valid: {error}")))?;
    // Return the list - Purpose: Hand it to the caller
    Ok(file.waivers)
}

// Define a function called waiver_extract_comment_waivers with the source text and its location - Purpose: Find waivers written in source comments
pub fn waiver_extract_comment_waivers(text: &str, location: &str) -> Vec<(Waiver, usize)> {
    // Create the result list - Purpose: Collect waivers with their lines
    let mut found = Vec::new();
    // Loop block: for each line with its number, look for the marker - Purpose: Waivers live in comments
    for (index, line) in text.lines().enumerate() {
        // Locate the marker - Purpose: Only lines with the marker count
        let Some(position) = line.find(WAIVER_MARKER) else { continue };
        // Read the key=value words after the marker - Purpose: owner= and expires_at=
        let words: Vec<&str> = line[position + WAIVER_MARKER.len()..].split_whitespace().collect();
        // Find a value by key - Purpose: Read each setting
        let find = |key: &str| words.iter().find_map(|word| word.strip_prefix(&format!("{key}="))).unwrap_or("").to_string();
        // Build the waiver - Purpose: Identifier names its place
        found.push((Waiver { waiver_identifier: format!("comment:{}:{}", location, index + 1), finding_kind: None, fingerprint_identifier: None, location_pattern: Some(location.to_string()), owner: find("owner"), reason: find("reason"), expires_at: find("expires_at") }, index + 1));
    }
    // Return the list - Purpose: Hand it to the caller
    found
}

// Define a function called waiver_validate with a waiver, today and the maximum days - Purpose: Apply the waiver rules of the Specification
pub fn waiver_validate(waiver: &Waiver, today: CalendarDate, maximum_days: i64) -> WaiverStatus {
    // Conditional block: no owner is invalid - Purpose: Every waiver needs someone accountable
    if waiver.owner.trim().is_empty() { return WaiverStatus::Invalid("the waiver has no owner".to_string()); }
    // Parse the expiry date - Purpose: A missing or unreadable date is invalid
    let Some(expiry) = clock_parse_date(&waiver.expires_at) else { return WaiverStatus::Invalid("the waiver has no valid expires_at date written as year-month-day".to_string()) };
    // Compute the days from today to the expiry - Purpose: Negative means expired
    let remaining = clock_days_from_date(expiry) - clock_days_from_date(today);
    // Conditional block: an expiry earlier than today means expired - Purpose: Expired waivers are void
    if remaining < 0 { return WaiverStatus::Expired; }
    // Conditional block: an expiry beyond the maximum is invalid - Purpose: No waiver lasts forever
    if remaining > maximum_days { return WaiverStatus::Invalid(format!("the waiver lasts longer than the maximum of {maximum_days} days")); }
    // Return valid - Purpose: Usable
    WaiverStatus::Valid
}

// Define a function called waiver_covers with a waiver, an optional line and a record - Purpose: Decide whether a waiver names a record
fn waiver_covers(waiver: &Waiver, line: Option<usize>, record: &FingerprintRecord) -> bool {
    // Conditional block: a waiver naming a fingerprint covers matching records - Purpose: Content-addressed waivers
    if let Some(identifier) = &waiver.fingerprint_identifier { return identifier == &record.fingerprint_identifier; }
    // Read the pattern - Purpose: Location based waivers
    let Some(pattern) = &waiver.location_pattern else { return false };
    // Conditional block: a comment waiver covers the operation holding the comment or just below it - Purpose: Comments sit above or inside the code they excuse
    if let Some(line) = line { return pattern == &record.source_location.location && line + 1 >= record.source_location.start_line && line <= record.source_location.end_line; }
    // Return whether the pattern matches the location - Purpose: File waivers use wildcard patterns
    location_glob_match(pattern, &record.source_location.location)
}

// Define a function called waiver_apply_waivers with records, file warnings, waivers, today and the maximum days - Purpose: Mark covered records and report bad waivers
pub fn waiver_apply_waivers(records: &mut [FingerprintRecord], warnings: &mut Vec<WarningRecord>, waivers: &[(Waiver, Option<usize>)], today: CalendarDate, maximum_days: i64) {
    // Loop block: for each waiver, validate and apply it - Purpose: The Pseudocode loop
    for (waiver, line) in waivers {
        // Validate the waiver - Purpose: Decide what it may do
        match waiver_validate(waiver, today, maximum_days) {
            // Arm for invalid waivers - Purpose: Warn and waive nothing
            WaiverStatus::Invalid(reason) => warnings.push(fingerprint_record_warning("invalid_waiver", "warning", &format!("waiver {}: {}", waiver.waiver_identifier, reason), None)),
            // Arm for expired waivers - Purpose: Warn on each covered record so the scan can raise an expired_waiver finding
            WaiverStatus::Expired => { for record in records.iter_mut().filter(|record| waiver_covers(waiver, *line, record)) { let location = Some(record.source_location.clone()); record.warnings.push(fingerprint_record_warning("expired_waiver", "warning", &format!("waiver {} expired on {}", waiver.waiver_identifier, waiver.expires_at), location)); } }
            // Arm for valid waivers - Purpose: Mark covered records
            WaiverStatus::Valid => { for record in records.iter_mut().filter(|record| waiver_covers(waiver, *line, record)) { if !record.waivers.contains(&waiver.waiver_identifier) { record.waivers.push(waiver.waiver_identifier.clone()); } } }
        }
    }
}
