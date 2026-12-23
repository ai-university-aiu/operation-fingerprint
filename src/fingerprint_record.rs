// Import the serde traits - Purpose: Read and write the records as JSON
use serde::{Deserialize, Serialize};
// Import the description type - Purpose: Embed the canonical description in each record
use crate::operation_description::OperationDescription;

// Derive the usual traits for the location - Purpose: Allow copying, comparing, and JSON conversion
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
// Define the structure called SourceLocation - Purpose: Say where an operation was found
pub struct SourceLocation {
    // Field holding the file location - Purpose: Name the file
    pub location: String,
    // Field holding the first line - Purpose: Point at the start of the operation
    pub start_line: usize,
    // Field holding the last line - Purpose: Point at the end of the operation
    pub end_line: usize,
    // Field holding the language - Purpose: Say which parser read it
    pub language: String,
}

// Derive the usual traits for the vector - Purpose: Allow copying, comparing, and JSON conversion
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
// Define the structure called SimilarityVector - Purpose: Carry the two sketches used for near-duplicate scoring
pub struct SimilarityVector {
    // Field holding the version - Purpose: Stop comparisons between sketches made by different rules
    pub similarity_version: String,
    // Field holding the MinHash signature - Purpose: Estimate the overlap of shingle sets
    pub minhash_signature: Vec<u32>,
    // Field holding the SimHash value as sixteen hexadecimal digits - Purpose: Estimate closeness by bit distance
    pub simhash_value: String,
}

// Derive the usual traits for the warning - Purpose: Allow copying, comparing, and JSON conversion
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
// Define the structure called WarningRecord - Purpose: Report anything the tool could not understand, never skipping silently
pub struct WarningRecord {
    // Field holding the code - Purpose: Give a stable machine-readable reason
    pub warning_code: String,
    // Field holding the severity - Purpose: Say how serious it is
    pub severity: String,
    // Field holding the message - Purpose: Explain in plain words
    pub message: String,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the optional location - Purpose: Point at the cause when known
    pub source_location: Option<SourceLocation>,
}

// Derive the usual traits for the record - Purpose: Allow copying, comparing, and JSON conversion
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
// Define the structure called FingerprintRecord - Purpose: Hold the full fingerprint of one operation
pub struct FingerprintRecord {
    // Field holding the identifier - Purpose: Name the operation by its content
    pub fingerprint_identifier: String,
    // Field holding the description - Purpose: Keep the canonical meaning next to its hash
    pub operation_description: OperationDescription,
    // Field holding the specification hash - Purpose: Detect equal meaning
    pub specification_hash: String,
    // Field holding the syntax tree hash - Purpose: Detect equal structure
    pub syntax_tree_hash: String,
    // Field holding the similarity vector - Purpose: Detect near duplicates
    pub similarity_vector: SimilarityVector,
    // Field holding the location - Purpose: Say where the operation lives
    pub source_location: SourceLocation,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default)]
    // Field holding the waiver identifiers - Purpose: Show which waivers apply
    pub waivers: Vec<String>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default)]
    // Field holding the warnings - Purpose: Attach per-operation warnings
    pub warnings: Vec<WarningRecord>,
}

// Derive the usual traits for the manifest - Purpose: Allow copying, comparing, and JSON conversion
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
// Define the structure called FingerprintManifest - Purpose: Be the file the hash command writes
pub struct FingerprintManifest {
    // Field holding the schema version - Purpose: Let readers detect format changes
    pub schema_version: String,
    // Field holding the tool version - Purpose: Record which build made the file
    pub tool_version: String,
    // Field holding the alias table version - Purpose: Record which table decided operation types
    pub alias_table_version: String,
    // Field holding the similarity version - Purpose: Record which sketch rules were used
    pub similarity_version: String,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the optional timestamp - Purpose: Stay absent by default so output is byte-identical
    pub generated_at: Option<String>,
    // Field holding the fingerprints - Purpose: Carry the records sorted for stable output
    pub fingerprints: Vec<FingerprintRecord>,
    // Field holding the warnings - Purpose: Carry file-level warnings
    pub warnings: Vec<WarningRecord>,
}

// Define a function called fingerprint_record_warning with a code, a severity, a message and a location - Purpose: Build warnings in one place
pub fn fingerprint_record_warning(code: &str, severity: &str, message: &str, location: Option<SourceLocation>) -> WarningRecord {
    // Return the warning - Purpose: Hand the caller a ready record
    WarningRecord { warning_code: code.to_string(), severity: severity.to_string(), message: message.to_string(), source_location: location }
}

// Define a function called fingerprint_record_sort with the records - Purpose: Sort by identifier then location for stable output
pub fn fingerprint_record_sort(records: &mut [FingerprintRecord]) {
    // Sort with the two keys - Purpose: Make output independent of file order
    records.sort_by(|left, right| (&left.fingerprint_identifier, &left.source_location).cmp(&(&right.fingerprint_identifier, &right.source_location)));
}
