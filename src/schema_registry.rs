// Import the JSON value type - Purpose: Validate any document
use serde_json::Value;
// Import the error helpers - Purpose: Report invalid documents as schema errors
use crate::error_model::{error_model_configuration, error_model_internal, error_model_schema, Outcome};

// Name the published schemas with their embedded text - Purpose: The files in the schemas folder are the single source of truth
const SCHEMAS: [(&str, &str); 11] = [
    // Entry for the alias table - Purpose: Editable data file
    ("alias_table", include_str!("../schemas/alias_table.schema.json")),
    // Entry for the configuration file - Purpose: Settings
    ("configuration_file", include_str!("../schemas/configuration_file.schema.json")),
    // Entry for the difference report - Purpose: diff output
    ("difference_report", include_str!("../schemas/difference_report.schema.json")),
    // Entry for the error response - Purpose: Problem details
    ("error_response", include_str!("../schemas/error_response.schema.json")),
    // Entry for the manifest - Purpose: hash output
    ("fingerprint_manifest", include_str!("../schemas/fingerprint_manifest.schema.json")),
    // Entry for the record - Purpose: One fingerprint
    ("fingerprint_record", include_str!("../schemas/fingerprint_record.schema.json")),
    // Entry for the description - Purpose: Canonical meaning
    ("operation_description", include_str!("../schemas/operation_description.schema.json")),
    // Entry for the scan report - Purpose: scan_repository output
    ("scan_report", include_str!("../schemas/scan_report.schema.json")),
    // Entry for the location - Purpose: Where an operation lives
    ("source_location", include_str!("../schemas/source_location.schema.json")),
    // Entry for the waiver file - Purpose: Known duplicates
    ("waiver_file", include_str!("../schemas/waiver_file.schema.json")),
    // Entry for the warning record - Purpose: Things not understood
    ("warning_record", include_str!("../schemas/warning_record.schema.json")),
];

// Define a function called schema_registry_names - Purpose: List the published schema names
pub fn schema_registry_names() -> Vec<&'static str> {
    // Return the names - Purpose: Sorted as stored
    SCHEMAS.iter().map(|(name, _)| *name).collect()
}

// Define a function called schema_registry_text with a name - Purpose: Fetch one published schema
pub fn schema_registry_text(name: &str) -> Option<&'static str> {
    // Return the text when the name is known - Purpose: Used by the validator and the web service
    SCHEMAS.iter().find(|(known, _)| *known == name).map(|(_, text)| *text)
}

// Define a function called schema_registry_detect with a document - Purpose: Guess which schema a document follows
pub fn schema_registry_detect(document: &Value) -> Option<&'static str> {
    // Conditional block: pick by distinctive keys - Purpose: Auto-detection for validate_manifest
    let has = |key: &str| document.get(key).is_some();
    // Return the schema name by shape - Purpose: Order matters, most specific first
    if has("fingerprints") { Some("fingerprint_manifest") } else if has("findings") { Some("scan_report") } else if has("verdict") && has("parameter_differences") { Some("difference_report") } else if has("entries") { Some("alias_table") } else if has("waivers") && !has("fingerprint_identifier") { Some("waiver_file") } else if has("fingerprint_identifier") { Some("fingerprint_record") } else if has("operation_type") { Some("operation_description") } else if has("error_code") { Some("error_response") } else if has("warning_code") { Some("warning_record") } else { None }
}

// Define a function called schema_registry_validate with a name and a document - Purpose: Check a document against its published schema
pub fn schema_registry_validate(name: &str, document: &Value) -> Outcome<()> {
    // Look up the schema text - Purpose: Unknown names are configuration errors
    let text = schema_registry_text(name).ok_or_else(|| error_model_configuration(&format!("there is no published schema named {name}")))?;
    // Parse the schema - Purpose: The embedded files are tested to be valid JSON
    let schema: Value = serde_json::from_str(text).map_err(|error| error_model_internal(&format!("the embedded schema {name} is broken: {error}")))?;
    // Build the validator - Purpose: Compile the schema once
    let validator = jsonschema::validator_for(&schema).map_err(|error| error_model_internal(&format!("the embedded schema {name} cannot be compiled: {error}")))?;
    // Collect the problems - Purpose: Report every violation, not only the first
    let problems: Vec<String> = validator.iter_errors(document).map(|error| format!("{} at {}", error, error.instance_path())).collect();
    // Conditional block: any problem makes the document invalid - Purpose: Exit code two
    if !problems.is_empty() { return Err(error_model_schema(&format!("the document does not follow the {name} schema: {}", problems.join("; ")))); }
    // Return success - Purpose: The document is valid
    Ok(())
}
