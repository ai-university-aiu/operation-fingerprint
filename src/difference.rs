// Import the strict JSON checker - Purpose: Refuse a repeated key before the document is read
use crate::strict_json_checking::strict_json_checking_check_bytes;
// Import the serde traits - Purpose: Write the report as JSON
use serde::{Deserialize, Serialize};
// Import the alias table - Purpose: Look up drift hints
use crate::alias_table::{alias_table_find_by_operation, AliasTable};
// Import the record types - Purpose: Compare records and descriptions
use crate::fingerprint_record::{FingerprintManifest, FingerprintRecord, SimilarityVector};
// Import the settings and services - Purpose: Load sides through the pipeline
use crate::configuration::Settings;
// Import the error helpers - Purpose: Report bad inputs
use crate::error_model::{error_model_configuration, error_model_schema, Outcome};
// Import the pipeline - Purpose: Fingerprint source files
use crate::fingerprinting::{fingerprinting_choose_language, fingerprinting_fingerprint_file, Services};
// Import the description type - Purpose: Compare canonical descriptions
use crate::operation_description::OperationDescription;
// Import the similarity helpers - Purpose: Score record pairs
use crate::similarity::{similarity_compare_vectors, similarity_round};
// Import set helpers - Purpose: Union of parameter names
use std::collections::BTreeSet;

// Derive the usual traits for a parameter difference - Purpose: Allow copying and JSON conversion
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
// Define the structure called ParameterDifference - Purpose: Name one setting that differs
pub struct ParameterDifference {
    // Field holding the parameter name - Purpose: Name the setting
    pub parameter_name: String,
    // Field holding the left value - Purpose: Show the first side
    pub left_value: String,
    // Field holding the right value - Purpose: Show the second side
    pub right_value: String,
    // Field holding the explanation - Purpose: Say what the values mean
    pub drift_explanation: String,
}

// Derive the usual traits for a field difference - Purpose: Allow copying and JSON conversion
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
// Define the structure called FieldDifference - Purpose: Name one description field that differs
pub struct FieldDifference {
    // Field holding the field name - Purpose: Name the field
    pub field_name: String,
    // Field holding the left value - Purpose: Show the first side
    pub left_value: String,
    // Field holding the right value - Purpose: Show the second side
    pub right_value: String,
}

// Derive the usual traits for the report - Purpose: Allow copying and JSON conversion
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
// Define the structure called DifferenceReport - Purpose: Be the file the diff command writes
pub struct DifferenceReport {
    // Field holding the schema version - Purpose: Let readers detect format changes
    pub schema_version: String,
    // Field holding the verdict - Purpose: The one-word answer
    pub verdict: String,
    // Field holding the score - Purpose: Zero to one
    pub similarity_score: f64,
    // Field holding the parameter differences - Purpose: Name every differing setting
    pub parameter_differences: Vec<ParameterDifference>,
    // Field holding the field differences - Purpose: Name every differing field
    pub field_differences: Vec<FieldDifference>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the left location - Purpose: Say what was compared when known
    pub left_location: Option<String>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the right location - Purpose: Say what was compared when known
    pub right_location: Option<String>,
}

// Derive debugging for a side - Purpose: Ease testing
#[derive(Clone, Debug)]
// Define the structure called ComparisonSide - Purpose: Hold one side of a comparison, with what is known about it
pub struct ComparisonSide {
    // Field holding the description - Purpose: Always known
    pub description: OperationDescription,
    // Field holding the tree hash - Purpose: Known for records only
    pub syntax_tree_hash: Option<String>,
    // Field holding the vector - Purpose: Known for records only
    pub similarity_vector: Option<SimilarityVector>,
    // Field holding the location - Purpose: Known for records only
    pub location: Option<String>,
}

// Define a function called difference_side_from_record with a record - Purpose: Build a side from a fingerprint record
pub fn difference_side_from_record(record: &FingerprintRecord) -> ComparisonSide {
    // Return the side - Purpose: Everything is known
    ComparisonSide { description: record.operation_description.clone(), syntax_tree_hash: Some(record.syntax_tree_hash.clone()), similarity_vector: Some(record.similarity_vector.clone()), location: Some(record.source_location.location.clone()) }
}

// Define a function called difference_explain_drift with a table, an operation type, a name and two values - Purpose: Say what two differing settings mean
fn difference_explain_drift(table: &AliasTable, operation_type: &str, name: &str, left: &str, right: &str) -> String {
    // Collect the hints from every entry of the type - Purpose: Any library entry may carry the hint
    let hints: Vec<_> = alias_table_find_by_operation(table, operation_type).into_iter().filter_map(|entry| entry.drift_hints.get(name)).collect();
    // Look up the meaning of each value - Purpose: Explain both sides
    let meaning = |value: &str| hints.iter().find_map(|hint| hint.get(value)).cloned();
    // Conditional block: choose by what is known - Purpose: Never invent an explanation
    match (meaning(left), meaning(right)) {
        // Arm for both known - Purpose: Full explanation
        (Some(first), Some(second)) => format!("{name} {left} means {first}, while {right} means {second}"),
        // Arm for only the left known - Purpose: Partial explanation
        (Some(first), None) => format!("{name} {left} means {first}"),
        // Arm for only the right known - Purpose: Partial explanation
        (None, Some(second)) => format!("{name} {right} means {second}"),
        // Arm for none known - Purpose: Say so plainly
        (None, None) => "no explanation is recorded in the alias table for this setting".to_string(),
    }
}

// Define a function called difference_compare_descriptions with two sides and a table - Purpose: List every parameter and field that differs
pub fn difference_compare_descriptions(left: &OperationDescription, right: &OperationDescription, table: &AliasTable) -> (Vec<ParameterDifference>, Vec<FieldDifference>) {
    // Create the parameter difference list - Purpose: Collect the differing settings
    let mut parameter_differences = Vec::new();
    // Collect the union of parameter names - Purpose: A setting present on one side only is a difference
    let names: BTreeSet<&String> = left.parameters.keys().chain(right.parameters.keys()).collect();
    // Loop block: for each name, compare the values - Purpose: Name the settings that differ
    for name in names {
        // Read both values - Purpose: Absent settings read as absent
        let (first, second) = (left.parameters.get(name).cloned().unwrap_or_else(|| "absent".to_string()), right.parameters.get(name).cloned().unwrap_or_else(|| "absent".to_string()));
        // Conditional block: if the values differ, then record the difference - Purpose: Name it with its explanation
        if first != second { parameter_differences.push(ParameterDifference { parameter_name: name.clone(), drift_explanation: difference_explain_drift(table, &left.operation_type, name, &first, &second), left_value: first, right_value: second }); }
    }
    // Create the field difference list - Purpose: Collect differing fields
    let mut field_differences = Vec::new();
    // Create the field texts - Purpose: Compare fields by their JSON text
    let fields = [("state_mode", left.state_mode.clone(), right.state_mode.clone()), ("modality", left.modality.clone(), right.modality.clone()), ("input_schema", serde_json::to_string(&left.input_schema).unwrap_or_default(), serde_json::to_string(&right.input_schema).unwrap_or_default())];
    // Loop block: for each field, record a difference when the texts differ - Purpose: Name the differing fields
    for (name, first, second) in fields { if first != second { field_differences.push(FieldDifference { field_name: name.to_string(), left_value: first, right_value: second }); } }
    // Return both lists - Purpose: Hand them to the caller
    (parameter_differences, field_differences)
}

// Define a function called difference_description_score with two descriptions - Purpose: Score descriptions that have no similarity vectors
fn difference_description_score(left: &OperationDescription, right: &OperationDescription, differing: usize) -> f64 {
    // Count the items compared - Purpose: Four fields plus every setting
    let total = 4 + left.parameters.keys().chain(right.parameters.keys()).collect::<BTreeSet<_>>().len() + usize::from(left.operation_type != right.operation_type);
    // Return the fraction of items that agree - Purpose: One for identical descriptions
    similarity_round(1.0 - (differing + usize::from(left.operation_type != right.operation_type)) as f64 / total as f64)
}

// Define a function called difference_count_differences with two descriptions - Purpose: Count the settings and fields that differ without writing explanations
fn difference_count_differences(left: &OperationDescription, right: &OperationDescription) -> usize {
    // Collect the union of parameter names - Purpose: A setting present on one side only is a difference
    let names: BTreeSet<&String> = left.parameters.keys().chain(right.parameters.keys()).collect();
    // Count the settings whose values differ - Purpose: Absent settings read as absent on either side
    let parameters = names.iter().filter(|name| left.parameters.get(**name) != right.parameters.get(**name)).count();
    // Count the fields that differ - Purpose: The three named fields compared by their JSON text
    let fields = usize::from(left.state_mode != right.state_mode) + usize::from(left.modality != right.modality) + usize::from(left.input_schema != right.input_schema);
    // Return both counts added together - Purpose: The number of differences the report would list
    parameters + fields
}

// Define a function called difference_pair_score with two descriptions, two vectors and a method - Purpose: Give the one similarity score that both the diff command and the repository scan report
pub fn difference_pair_score(left: &OperationDescription, right: &OperationDescription, vectors: Option<(&SimilarityVector, &SimilarityVector)>, method: &str) -> f64 {
    // Conditional block: different operation types are scored by their sketches when sketches exist - Purpose: Unrelated operations share no named settings to count
    if let (true, Some((first, second))) = (left.operation_type != right.operation_type, vectors) { return similarity_compare_vectors(first, second, method); }
    // Return the share of agreeing description items - Purpose: The same operation type is scored by what differs, so the number matches the named differences
    difference_description_score(left, right, difference_count_differences(left, right))
}

// Define a function called difference_compare_sides with two sides, a table and a method - Purpose: Produce the full difference report
pub fn difference_compare_sides(left: &ComparisonSide, right: &ComparisonSide, table: &AliasTable, method: &str) -> DifferenceReport {
    // Compare the descriptions - Purpose: Find every difference
    let (parameter_differences, field_differences) = difference_compare_descriptions(&left.description, &right.description, table);
    // Compute the score - Purpose: Use the one shared scoring rule so the scan and the diff agree
    let score = difference_pair_score(&left.description, &right.description, left.similarity_vector.as_ref().zip(right.similarity_vector.as_ref()), method);
    // Decide the verdict - Purpose: Follow the Pseudocode
    let verdict = if left.description.operation_type != right.description.operation_type { "different_operation" } else if !field_differences.is_empty() { "structural_difference" } else if !parameter_differences.is_empty() { "parameter_drift" } else if left.syntax_tree_hash == right.syntax_tree_hash { "identical" } else { "equivalent" };
    // Return the report - Purpose: Hand it to the caller
    DifferenceReport { schema_version: "1".to_string(), verdict: verdict.to_string(), similarity_score: if verdict == "identical" || verdict == "equivalent" { 1.0 } else { score }, parameter_differences, field_differences, left_location: left.location.clone(), right_location: right.location.clone() }
}

// Define a function called difference_side_from_json with a JSON document - Purpose: Read one side from a manifest, a record or a bare description
fn difference_side_from_json(document: &serde_json::Value, location: &str) -> Outcome<ComparisonSide> {
    // Conditional block: a manifest must hold exactly one fingerprint - Purpose: Comparison is between two operations
    if document.get("fingerprints").is_some() {
        // Parse the manifest - Purpose: Typed access
        let manifest: FingerprintManifest = serde_json::from_value(document.clone()).map_err(|error| error_model_schema(&format!("{location} is not a valid fingerprint manifest: {error}")))?;
        // Conditional block: other counts are refused - Purpose: Never guess which operation was meant
        if manifest.fingerprints.len() != 1 { return Err(error_model_configuration(&format!("diff needs exactly one operation on each side, but {location} holds {}", manifest.fingerprints.len()))); }
        // Return the side - Purpose: From the single record
        return Ok(difference_side_from_record(&manifest.fingerprints[0]));
    }
    // Conditional block: a single record - Purpose: Records are accepted directly
    if document.get("operation_description").is_some() {
        // Parse the record - Purpose: Typed access
        let record: FingerprintRecord = serde_json::from_value(document.clone()).map_err(|error| error_model_schema(&format!("{location} is not a valid fingerprint record: {error}")))?;
        // Return the side - Purpose: From the record
        return Ok(difference_side_from_record(&record));
    }
    // Parse a bare description - Purpose: The remaining accepted form
    let description: OperationDescription = serde_json::from_value(document.clone()).map_err(|error| error_model_schema(&format!("{location} is not a manifest, a record or an operation description: {error}")))?;
    // Return the side - Purpose: Only the description is known
    Ok(ComparisonSide { description, syntax_tree_hash: None, similarity_vector: None, location: Some(location.to_string()) })
}

// Define a function called difference_load_side with a location, settings and services - Purpose: Load one side from a source file or a JSON document
pub fn difference_load_side(location: &str, settings: &Settings, services: &Services) -> Outcome<ComparisonSide> {
    // Conditional block: source files are fingerprinted first - Purpose: Two source locations may be compared directly
    if fingerprinting_choose_language(location) != "unsupported" {
        // Fingerprint the file - Purpose: Same pipeline as the hash command
        let result = fingerprinting_fingerprint_file(location, settings, services)?;
        // Conditional block: exactly one operation is required - Purpose: Never guess which operation was meant
        if result.records.len() != 1 { return Err(error_model_configuration(&format!("diff needs exactly one operation on each side, but {location} holds {}", result.records.len()))); }
        // Return the side - Purpose: From the single record
        return Ok(difference_side_from_record(&result.records[0]));
    }
    // Read the document bytes - Purpose: Check them before they are parsed
    let document_bytes = services.storage.storage_adapter_read_bytes(location)?;
    // Refuse a repeated key - Purpose: A repeat in a document being compared is a mistake or tampering
    strict_json_checking_check_bytes(&document_bytes).map_err(|message| error_model_schema(&format!("{location} is not valid JSON: {message}")))?;
    // Read the JSON document - Purpose: Manifests and descriptions
    let document: serde_json::Value = serde_json::from_slice(&document_bytes).map_err(|error| error_model_schema(&format!("{location} is not valid JSON: {error}")))?;
    // Convert to a side - Purpose: Accept the three JSON forms
    difference_side_from_json(&document, location)
}

// Define a function called difference_run_diff_command with two locations, settings and services - Purpose: Compare two inputs and choose the exit code
pub fn difference_run_diff_command(left: &str, right: &str, settings: &Settings, services: &Services) -> Outcome<(DifferenceReport, i32)> {
    // Load both sides - Purpose: Source files or JSON documents
    let (first, second) = (difference_load_side(left, settings, services)?, difference_load_side(right, settings, services)?);
    // Compare them - Purpose: Build the report
    let report = difference_compare_sides(&first, &second, &settings.alias_table, &settings.similarity_method);
    // Choose the exit code - Purpose: Zero for identical or equivalent, one for anything else
    let code = if report.verdict == "identical" || report.verdict == "equivalent" { 0 } else { 1 };
    // Return both - Purpose: Hand them to the caller
    Ok((report, code))
}
