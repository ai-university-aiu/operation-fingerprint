// Import the JSON value type and macro - Purpose: Build SARIF as plain data
use serde_json::{json, Value};
// Import the alias table - Purpose: Render it for list_aliases
use crate::alias_table::AliasTable;
// Import the canonical writers - Purpose: Fixed bytes for JSON output
use crate::canonical_json::{canonical_json_pretty, canonical_json_value};
// Import the difference types - Purpose: Render the difference report
use crate::difference::DifferenceReport;
// Import the error helpers - Purpose: Refuse formats that do not fit a document
use crate::error_model::{error_model_configuration, Outcome};
// Import the record types - Purpose: Render manifests
use crate::fingerprint_record::FingerprintManifest;
// Import the scan types - Purpose: Render scan reports
use crate::repository_scanner::{Finding, ScanReport};
// Import the storage trait - Purpose: Write output through the adapter
use crate::storage_adapter::StorageAdapter;
// Import the writing trait - Purpose: Print to a replaceable standard output
use std::io::Write;

// Define a function called report_writer_unsupported with a format and a document name - Purpose: Refuse formats that make no sense for a document
fn report_writer_unsupported(format: &str, document: &str) -> OperationFingerprintErrorAlias {
    // Return a configuration error - Purpose: Exit code two
    error_model_configuration(&format!("the output format {format} is not available for {document}"))
}

// Define the type alias called OperationFingerprintErrorAlias - Purpose: Keep the signature above short
type OperationFingerprintErrorAlias = crate::error_model::OperationFingerprintError;

// Define a function called report_writer_manifest with a manifest and a format - Purpose: Render a fingerprint manifest
pub fn report_writer_manifest(manifest: &FingerprintManifest, format: &str) -> Outcome<String> {
    // Conditional block: choose by format - Purpose: JSON is the contract, text is for people
    match format {
        // Arm for JSON - Purpose: Canonical bytes
        "json" => Ok(canonical_json_pretty(&canonical_json_value(manifest))),
        // Arm for text - Purpose: Readable lines
        "text" => { let mut lines = vec![format!("operation_fingerprint manifest: {} operations, {} warnings", manifest.fingerprints.len(), manifest.warnings.len())]; for record in &manifest.fingerprints { lines.push(format!("{}  {}  {}:{}-{}  {}", &record.specification_hash[..19], record.operation_description.operation_type, record.source_location.location, record.source_location.start_line, record.source_location.end_line, record.operation_description.recognition_source)); } for warning in &manifest.warnings { lines.push(format!("warning {} {}", warning.warning_code, warning.message)); } Ok(lines.join("\n") + "\n") }
        // Arm for everything else - Purpose: DOT and SARIF belong to scan results
        other => Err(report_writer_unsupported(other, "a fingerprint manifest")),
    }
}

// Define a function called report_writer_difference with a report, a format and a flag - Purpose: Render a difference report
pub fn report_writer_difference(report: &DifferenceReport, format: &str, show_parameters: bool) -> Outcome<String> {
    // Conditional block: choose by format - Purpose: JSON always holds every detail
    match format {
        // Arm for JSON - Purpose: Canonical bytes
        "json" => Ok(canonical_json_pretty(&canonical_json_value(report))),
        // Arm for text - Purpose: Verdict, score and, on request, every difference
        "text" => { let mut lines = vec![format!("verdict: {}", report.verdict), format!("similarity_score: {}", report.similarity_score)]; for difference in &report.field_differences { lines.push(format!("field {}: {} against {}", difference.field_name, difference.left_value, difference.right_value)); } if show_parameters { for difference in &report.parameter_differences { lines.push(format!("parameter {}: {} against {} - {}", difference.parameter_name, difference.left_value, difference.right_value, difference.drift_explanation)); } } else if !report.parameter_differences.is_empty() { lines.push(format!("{} parameter difference(s); add --show_parameters to see them", report.parameter_differences.len())); } Ok(lines.join("\n") + "\n") }
        // Arm for everything else - Purpose: DOT and SARIF belong to scan results
        other => Err(report_writer_unsupported(other, "a difference report")),
    }
}

// Define a function called report_writer_member_name with a location - Purpose: Name a member for text and DOT
fn report_writer_member_name(location: &crate::fingerprint_record::SourceLocation) -> String {
    // Return location, colon, lines - Purpose: A readable unique name
    format!("{}:{}-{}", location.location, location.start_line, location.end_line)
}

// Define a function called report_writer_dot with a scan report - Purpose: Draw duplicate clusters in the DOT language
fn report_writer_dot(report: &ScanReport) -> String {
    // Create the output lines - Purpose: Header first
    let mut lines = vec!["graph operation_fingerprint {".to_string(), "  node [shape=box];".to_string()];
    // Create the set of drawn nodes - Purpose: One node per operation
    let mut drawn = std::collections::BTreeSet::new();
    // Loop block: for each relation finding, draw its nodes and edges - Purpose: Only duplicate relations are drawn
    for finding in report.findings.iter().filter(|finding| ["exact_duplicate", "near_duplicate", "structural_twin"].contains(&finding.finding_kind.as_str())) {
        // Name the members - Purpose: Node names
        let names: Vec<String> = finding.members.iter().map(|member| report_writer_member_name(&member.source_location)).collect();
        // Loop block: for each name, declare the node once - Purpose: No repeats
        for name in &names { if drawn.insert(name.clone()) { lines.push(format!("  {};", serde_json::to_string(name).unwrap_or_default())); } }
        // Loop block: for each pair of members, draw an edge - Purpose: One edge per relation, labeled with the score
        for (position, left) in names.iter().enumerate() { for right in &names[position + 1..] { lines.push(format!("  {} -- {} [label=\"{}\"];", serde_json::to_string(left).unwrap_or_default(), serde_json::to_string(right).unwrap_or_default(), finding.similarity_score)); } }
    }
    // Close the graph - Purpose: Finish the document
    lines.push("}".to_string());
    // Return the text - Purpose: Hand it to the caller
    lines.join("\n") + "\n"
}

// Define a function called report_writer_sarif_result with a finding - Purpose: Build one SARIF result for one finding
fn report_writer_sarif_result(finding: &Finding) -> Value {
    // Build the locations of all members - Purpose: Every member is shown in the review view
    let locations: Vec<Value> = finding.members.iter().map(|member| json!({"physicalLocation": {"artifactLocation": {"uri": member.source_location.location}, "region": {"startLine": member.source_location.start_line.max(1), "endLine": member.source_location.end_line.max(member.source_location.start_line).max(1)}}})).collect();
    // Build the result - Purpose: One per finding
    let mut result = json!({"ruleId": finding.finding_kind, "level": finding.severity, "message": {"text": format!("{} involving {} operation(s), similarity score {}", finding.finding_kind, finding.members.len(), finding.similarity_score)}, "locations": locations, "partialFingerprints": {"findingIdentifier": finding.finding_identifier}});
    // Conditional block: waived findings carry a suppression - Purpose: They stay visible but marked
    if finding.waived { result["suppressions"] = json!([{"kind": "external", "justification": format!("waived by {}", finding.waiver_reference.clone().unwrap_or_default())}]); }
    // Return the result - Purpose: Hand it to the caller
    result
}

// Define a function called report_writer_sarif with a scan report - Purpose: Write SARIF version 2.1.0
fn report_writer_sarif(report: &ScanReport) -> String {
    // Collect the rule names used - Purpose: One rule per finding kind
    let rules: std::collections::BTreeSet<&str> = report.findings.iter().map(|finding| finding.finding_kind.as_str()).collect();
    // Build the document - Purpose: Follow the SARIF 2.1.0 shape
    let document = json!({"version": "2.1.0", "$schema": "https://json.schemastore.org/sarif-2.1.0.json", "runs": [{"tool": {"driver": {"name": "operation_fingerprint", "version": env!("CARGO_PKG_VERSION"), "rules": rules.iter().map(|rule| json!({"id": rule})).collect::<Vec<_>>()}}, "results": report.findings.iter().map(report_writer_sarif_result).collect::<Vec<_>>()}]});
    // Return the pretty text - Purpose: Canonical bytes
    canonical_json_pretty(&document)
}

// Define a function called report_writer_scan with a report and a format - Purpose: Render a scan report
pub fn report_writer_scan(report: &ScanReport, format: &str) -> Outcome<String> {
    // Conditional block: choose by format - Purpose: JSON, text, DOT and SARIF
    match format {
        // Arm for JSON - Purpose: Canonical bytes
        "json" => Ok(canonical_json_pretty(&canonical_json_value(report))),
        // Arm for DOT - Purpose: Duplicate clusters
        "dot" => Ok(report_writer_dot(report)),
        // Arm for SARIF - Purpose: Code review views
        "sarif" => Ok(report_writer_sarif(report)),
        // Arm for text - Purpose: Readable lines
        "text" => { let mut lines = vec![format!("scan of {}: {} files, {} operations, verdict {}", report.root_location, report.files_scanned, report.operations_found, report.verdict)]; for finding in &report.findings { lines.push(format!("[{}] {}{} score {}: {}", finding.severity, finding.finding_kind, if finding.waived { " (waived)" } else { "" }, finding.similarity_score, finding.members.iter().map(|member| report_writer_member_name(&member.source_location)).collect::<Vec<_>>().join(", "))); } for warning in &report.warnings { lines.push(format!("warning {} {}", warning.warning_code, warning.message)); } Ok(lines.join("\n") + "\n") }
        // Arm for everything else - Purpose: Unknown format
        other => Err(report_writer_unsupported(other, "a scan report")),
    }
}

// Define a function called report_writer_aliases with an alias table and a format - Purpose: Render the table in effect, grouped by operation type
pub fn report_writer_aliases(table: &AliasTable, format: &str) -> Outcome<String> {
    // Group library names by operation type - Purpose: Show which calls share a type
    let mut groups: std::collections::BTreeMap<&str, Vec<&str>> = std::collections::BTreeMap::new();
    // Loop block: for each entry, add its name - Purpose: Fill the groups
    for entry in &table.entries { groups.entry(entry.operation_type.as_str()).or_default().push(entry.library_name.as_str()); }
    // Conditional block: choose by format - Purpose: JSON and text
    match format {
        // Arm for JSON - Purpose: Canonical bytes
        "json" => Ok(canonical_json_pretty(&json!({"alias_table_version": table.alias_table_version, "operation_types": groups}))),
        // Arm for text - Purpose: One block per type
        "text" => Ok(groups.iter().map(|(operation, names)| format!("{operation}\n{}\n", names.iter().map(|name| format!("  {name}")).collect::<Vec<_>>().join("\n"))).collect::<Vec<_>>().join("")),
        // Arm for everything else - Purpose: Not available
        other => Err(report_writer_unsupported(other, "the alias listing")),
    }
}

// Define a function called report_writer_emit with a text, an optional output location, storage and standard output - Purpose: Deliver a rendered document
pub fn report_writer_emit(text: &str, out: Option<&str>, storage: &dyn StorageAdapter, standard_output: &mut dyn Write) -> Outcome<()> {
    // Conditional block: if an output location is named, then write there - Purpose: --out
    if let Some(location) = out { return storage.storage_adapter_write_bytes(location, text.as_bytes()); }
    // Write to standard output - Purpose: The default destination
    standard_output.write_all(text.as_bytes()).map_err(|error| crate::error_model::error_model_internal(&format!("cannot write to standard output: {error}")))
}
