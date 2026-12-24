// Import the strict JSON checker - Purpose: Refuse a repeated key before the document is read
use crate::strict_json_checking::strict_json_checking_check_bytes;
// Import the serde traits - Purpose: Write the report as JSON
use serde::{Deserialize, Serialize};
// Import the settings - Purpose: Threshold, method, gates and waivers
use crate::configuration::Settings;
// Import the error helpers - Purpose: Report bad baselines as schema errors
use crate::error_model::{error_model_schema, Outcome};
// Import the pipeline - Purpose: Fingerprint every file
use crate::fingerprinting::{fingerprinting_choose_language, fingerprinting_fingerprint_file, Services};
// Import the record types - Purpose: Findings point at records
use crate::fingerprint_record::{FingerprintManifest, FingerprintRecord, SourceLocation, WarningRecord};
// Import the hashing function - Purpose: Give each finding a content-based identifier
use crate::hashing::hashing_sha256_hex;
// Import matching - Purpose: Classify pairs and cluster them
use crate::matching::{matching_build_clusters, matching_class_name, matching_classify_pair, PairClass};
// Import the candidate pair search - Purpose: Avoid comparing everything with everything on large inputs
use crate::similarity::{similarity_find_candidate_pairs, similarity_round};
// Import set types - Purpose: Normalize path lists
use std::collections::BTreeSet;

// Derive the usual traits for a member - Purpose: Allow copying and JSON conversion
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
// Define the structure called FindingMember - Purpose: Point at one operation in a finding
pub struct FindingMember {
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the identifier - Purpose: Name the operation by content, absent for unparseable code
    pub fingerprint_identifier: Option<String>,
    // Field holding the location - Purpose: Say where it lives
    pub source_location: SourceLocation,
}

// Derive the usual traits for a finding - Purpose: Allow copying and JSON conversion
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
// Define the structure called Finding - Purpose: One result of a scan
pub struct Finding {
    // Field holding the identifier - Purpose: Name the finding
    pub finding_identifier: String,
    // Field holding the kind - Purpose: exact_duplicate, near_duplicate, structural_twin, unparseable_operation or expired_waiver
    pub finding_kind: String,
    // Field holding the severity - Purpose: error, warning or note
    pub severity: String,
    // Field holding the members - Purpose: The operations involved
    pub members: Vec<FindingMember>,
    // Field holding the score - Purpose: Lowest pair score inside the cluster
    pub similarity_score: f64,
    // Field holding the waived flag - Purpose: Waived findings stay visible
    pub waived: bool,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the waiver reference - Purpose: Say which waiver applies
    pub waiver_reference: Option<String>,
}

// Derive the usual traits for a scan report - Purpose: Allow copying and JSON conversion
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
// Define the structure called ScanReport - Purpose: Be the file the scan_repository command writes
pub struct ScanReport {
    // Field holding the schema version - Purpose: Let readers detect format changes
    pub schema_version: String,
    // Field holding the root - Purpose: What was scanned
    pub root_location: String,
    // Field holding the threshold - Purpose: The near-duplicate score used
    pub threshold: f64,
    // Field holding the method - Purpose: The similarity method used
    pub similarity_method: String,
    // Field holding the file count - Purpose: How many files were fingerprinted
    pub files_scanned: usize,
    // Field holding the operation count - Purpose: How many operations were found
    pub operations_found: usize,
    // Field holding the verdict - Purpose: pass or fail
    pub verdict: String,
    // Field holding the findings - Purpose: The results
    pub findings: Vec<Finding>,
    // Field holding the warnings - Purpose: Everything the tool could not understand
    pub warnings: Vec<WarningRecord>,
}

// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Clone, Debug, Default)]
// Define the structure called ScanOptions - Purpose: Carry the scan-only options from the command line
pub struct ScanOptions {
    // Field holding the baseline manifest location - Purpose: Compare against an earlier manifest as well
    pub baseline_manifest: Option<String>,
    // Field holding the path list location - Purpose: Limit the scan to changed files
    pub only_paths_listed_in: Option<String>,
}

// Define a function called repository_scanner_clean_path with a path - Purpose: Compare paths without a leading dot-slash
fn repository_scanner_clean_path(path: &str) -> String {
    // Return the path without leading dot-slash - Purpose: ./a.py and a.py are the same file
    path.trim().trim_start_matches("./").to_string()
}

// Define a function called repository_scanner_relative with a location and the scan root - Purpose: Give the part of a location below the scan root, so that the same files scanned through a local path or a cloud address are named alike
fn repository_scanner_relative(location: &str, root: &str) -> String {
    // Normalize the root - Purpose: Match it with or without a trailing slash and a leading dot-slash
    let prefix = format!("{}/", root.trim().trim_start_matches("./").trim_end_matches('/'));
    // Normalize the location the same way - Purpose: Compare like with like
    let cleaned = location.trim().trim_start_matches("./");
    // Return the part below the root, or the whole location when it lies elsewhere - Purpose: Baseline records keep their own recorded location
    cleaned.strip_prefix(prefix.as_str()).unwrap_or(cleaned).to_string()
}

// Define a function called repository_scanner_severity with a kind - Purpose: Give each finding kind its severity
fn repository_scanner_severity(kind: &str) -> &'static str {
    // Conditional block: choose by kind - Purpose: Exact duplicates are errors, the rest need a look
    match kind { "exact_duplicate" => "error", "near_duplicate" | "unparseable_operation" | "expired_waiver" => "warning", _ => "note" }
}

// Define a function called repository_scanner_member with a record - Purpose: Build a member from a record
fn repository_scanner_member(record: &FingerprintRecord) -> FindingMember {
    // Return the member - Purpose: Identifier and location
    FindingMember { fingerprint_identifier: Some(record.fingerprint_identifier.clone()), source_location: record.source_location.clone() }
}

// Define a function called repository_scanner_waiver_for with records, a kind and settings - Purpose: Find the waiver that covers a finding
fn repository_scanner_waiver_for(members: &[&FingerprintRecord], kind: &str, settings: &Settings) -> Option<String> {
    // Gather the waiver identifiers of all members - Purpose: Any member's waiver covers the finding
    let mut identifiers: Vec<&String> = members.iter().flat_map(|record| record.waivers.iter()).collect();
    // Sort and deduplicate - Purpose: Stable choice
    identifiers.sort();
    // Return the first applicable waiver - Purpose: Comment waivers always apply, file waivers apply when their kind matches
    identifiers.into_iter().find(|identifier| identifier.starts_with("comment:") || settings.waivers.iter().find(|waiver| &waiver.waiver_identifier == *identifier).map(|waiver| waiver.finding_kind.as_deref().is_none_or(|wanted| wanted == kind)).unwrap_or(true)).cloned()
}

// Define a function called repository_scanner_build_findings with the records, pair results and settings - Purpose: Turn pair classes into cluster findings
pub fn repository_scanner_build_findings(records: &[FingerprintRecord], pairs: &[(usize, usize, PairClass, f64)], settings: &Settings, root: &str) -> Vec<Finding> {
    // Create the findings list - Purpose: Collect results
    let mut findings = Vec::new();
    // Loop block: for each class and each waived state, cluster the matching pairs - Purpose: A waived copy must not hide the unwaived duplicates beside it
    for (class, waived) in [PairClass::ExactDuplicate, PairClass::StructuralTwin, PairClass::NearDuplicate].into_iter().flat_map(|class| [(class, false), (class, true)]) {
        // Name the kind - Purpose: finding_kind text
        let kind = matching_class_name(class);
        // Select the pairs of this class and waived state - Purpose: Only these pairs join clusters
        let selected: Vec<&(usize, usize, PairClass, f64)> = pairs.iter().filter(|pair| pair.2 == class && repository_scanner_waiver_for(&[&records[pair.0], &records[pair.1]], kind, settings).is_some() == waived).collect();
        // Build the links - Purpose: Index pairs
        let links: Vec<(usize, usize)> = selected.iter().map(|pair| (pair.0, pair.1)).collect();
        // Loop block: for each cluster, build a finding - Purpose: Members sorted by location
        for cluster in matching_build_clusters(records.len(), &links) {
            // Gather the member records - Purpose: Read their data
            let mut members: Vec<&FingerprintRecord> = cluster.iter().map(|index| &records[*index]).collect();
            // Sort by location below the scan root - Purpose: Stable order that does not depend on how the root is written
            members.sort_by_key(|record| (repository_scanner_relative(&record.source_location.location, root), record.source_location.start_line, record.source_location.end_line));
            // Compute the lowest pair score inside the cluster - Purpose: Honest score for chains
            let score = selected.iter().filter(|pair| cluster.contains(&pair.0) && cluster.contains(&pair.1)).map(|pair| pair.3).fold(1.0, f64::min);
            // Look for the waiver reference - Purpose: Waived findings stay visible and name their waiver
            let waiver = if waived { repository_scanner_waiver_for(&members, kind, settings) } else { None };
            // Build the identifier from the kind and members - Purpose: Content-based and stable
            let seed = format!("{kind}|{waived}|{}", members.iter().map(|record| format!("{}@{}:{}", record.fingerprint_identifier, repository_scanner_relative(&record.source_location.location, root), record.source_location.start_line)).collect::<Vec<_>>().join("|"));
            // Add the finding - Purpose: Keep it
            findings.push(Finding { finding_identifier: format!("finding_{}", &hashing_sha256_hex(seed.as_bytes())[..16]), finding_kind: kind.to_string(), severity: repository_scanner_severity(kind).to_string(), members: members.iter().map(|record| repository_scanner_member(record)).collect(), similarity_score: similarity_round(score), waived, waiver_reference: waiver });
        }
    }
    // Return the findings - Purpose: Hand them to the caller
    findings
}

// Define a function called repository_scanner_warning_findings with records and warnings - Purpose: Raise findings for unparseable code and expired waivers
fn repository_scanner_warning_findings(records: &[FingerprintRecord], warnings: &[WarningRecord], root: &str) -> Vec<Finding> {
    // Collect warnings from the files and from the records - Purpose: Expired waivers sit on records
    let all: Vec<&WarningRecord> = warnings.iter().chain(records.iter().flat_map(|record| record.warnings.iter())).filter(|warning| ["unparseable_operation", "dynamic_reflection", "expired_waiver"].contains(&warning.warning_code.as_str())).collect();
    // Build one finding per warning with a location - Purpose: Each is reported individually
    all.into_iter().filter_map(|warning| { let location = warning.source_location.clone()?; let kind = if warning.warning_code == "expired_waiver" { "expired_waiver" } else { "unparseable_operation" }; let seed = format!("{kind}|{}|{}|{}", repository_scanner_relative(&location.location, root), location.start_line, warning.message); Some(Finding { finding_identifier: format!("finding_{}", &hashing_sha256_hex(seed.as_bytes())[..16]), finding_kind: kind.to_string(), severity: repository_scanner_severity(kind).to_string(), members: vec![FindingMember { fingerprint_identifier: None, source_location: location }], similarity_score: 0.0, waived: false, waiver_reference: None }) }).collect()
}

// Define a function called repository_scanner_decide_exit_code with the findings and settings - Purpose: Turn unwaived findings into the gate result
pub fn repository_scanner_decide_exit_code(findings: &[Finding], settings: &Settings) -> i32 {
    // Loop block: for each unwaived finding, apply the gate options - Purpose: The Pseudocode loop
    for finding in findings.iter().filter(|finding| !finding.waived) {
        // Conditional block: choose by kind - Purpose: Each option gates its own kinds
        let fails = match finding.finding_kind.as_str() { "exact_duplicate" => settings.fail_on_exact_duplicate || settings.fail_on_near_duplicate, "near_duplicate" => settings.fail_on_near_duplicate, "unparseable_operation" | "expired_waiver" => settings.fail_on_unparseable, _ => false };
        // Conditional block: any failing finding fails the gate - Purpose: Exit code one
        if fails { return 1; }
    }
    // Return zero - Purpose: The gate passed
    0
}

// Define a function called repository_scanner_scan_repository with a root, options, settings and services - Purpose: Find exact and near duplicates across a folder
pub fn repository_scanner_scan_repository(root: &str, options: &ScanOptions, settings: &Settings, services: &Services) -> Outcome<ScanReport> {
    // List the files - Purpose: Sorted, ignoring patterns, never following links
    let mut locations: Vec<String> = services.storage.storage_adapter_list(root, &settings.ignore_patterns)?.into_iter().filter(|file| fingerprinting_choose_language(file) != "unsupported").collect();
    // Conditional block: if a path list limits the scan, then intersect - Purpose: Pre-commit hooks pass changed files
    if let Some(list_location) = &options.only_paths_listed_in {
        // Read the list - Purpose: One path per line
        let wanted: BTreeSet<String> = String::from_utf8_lossy(&services.storage.storage_adapter_read_bytes(list_location)?).lines().filter(|line| !line.trim().is_empty()).map(repository_scanner_clean_path).collect();
        // Keep only the listed files - Purpose: Intersect
        locations.retain(|location| wanted.contains(&repository_scanner_clean_path(location)));
    }
    // Create the collectors - Purpose: Records and warnings from all files
    let (mut records, mut warnings) = (Vec::new(), Vec::new());
    // Loop block: for each file, fingerprint it - Purpose: The Pseudocode loop
    for location in &locations { let result = fingerprinting_fingerprint_file(location, settings, services)?; records.extend(result.records); warnings.extend(result.warnings); }
    // Count the scanned records - Purpose: Baseline records are not scanned
    let scanned_count = records.len();
    // Conditional block: if a baseline manifest is named, then add its records - Purpose: Compare against an earlier state
    if let Some(baseline) = &options.baseline_manifest {
        // Read the manifest bytes - Purpose: Check them before they are parsed
        let baseline_bytes = services.storage.storage_adapter_read_bytes(baseline)?;
        // Refuse a repeated key - Purpose: A baseline read back from storage may have been tampered with
        strict_json_checking_check_bytes(&baseline_bytes).map_err(|message| error_model_schema(&format!("the baseline manifest is not valid: {message}")))?;
        // Parse the manifest - Purpose: Schema errors exit with code two
        let manifest: FingerprintManifest = serde_json::from_slice(&baseline_bytes).map_err(|error| error_model_schema(&format!("the baseline manifest is not valid: {error}")))?;
        // Add its records - Purpose: They sit after the scanned ones
        records.extend(manifest.fingerprints);
    }
    // Classify the candidate pairs - Purpose: Skip baseline-only pairs and a record against itself
    let mut pairs = Vec::new();
    // Loop block: for each candidate pair, classify it - Purpose: Find the relations
    for (left, right) in similarity_find_candidate_pairs(&records) {
        // Skip pairs with both sides in the baseline - Purpose: Old duplicates are not new findings
        if left >= scanned_count && right >= scanned_count { continue; }
        // Skip a record compared with itself under another name - Purpose: Same place, same operation
        if records[left].source_location == records[right].source_location { continue; }
        // Classify - Purpose: Exact, structural, near or distinct
        let (class, score) = matching_classify_pair(&records[left], &records[right], settings.threshold, &settings.similarity_method);
        // Keep related pairs - Purpose: Distinct pairs are not findings
        if class != PairClass::Distinct { pairs.push((left, right, class, score)); }
    }
    // Build the findings - Purpose: One per cluster
    let mut findings = repository_scanner_build_findings(&records, &pairs, settings, root);
    // Add warning findings - Purpose: Unparseable code and expired waivers
    findings.extend(repository_scanner_warning_findings(&records[..scanned_count], &warnings, root));
    // Sort the findings by kind, first location below the scan root and identifier - Purpose: Output independent of discovery order and of how the root is written
    findings.sort_by_key(|finding| (finding.finding_kind.clone(), repository_scanner_relative(&finding.members[0].source_location.location, root), finding.members[0].source_location.start_line, finding.finding_identifier.clone()));
    // Sort the warnings - Purpose: Stable output
    warnings.sort();
    // Decide the gate - Purpose: Exit code one means fail
    let verdict = if repository_scanner_decide_exit_code(&findings, settings) == 1 { "fail" } else { "pass" };
    // Return the report - Purpose: Hand it to the caller
    Ok(ScanReport { schema_version: "1".to_string(), root_location: root.to_string(), threshold: settings.threshold, similarity_method: settings.similarity_method.clone(), files_scanned: locations.len(), operations_found: scanned_count, verdict: verdict.to_string(), findings, warnings })
}
