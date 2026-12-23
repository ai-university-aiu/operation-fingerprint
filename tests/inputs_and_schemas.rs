// Declare the shared helpers - Purpose: Reuse the fixed settings and the in-memory pipeline
mod common;
// Import the helpers - Purpose: Shorter test bodies
use common::{common_fingerprint, common_settings};
// Import the canonical writers - Purpose: Check outputs against schemas
use operation_fingerprint::canonical_json::canonical_json_value;
// Import the clock - Purpose: Fixed date
use operation_fingerprint::clock::{CalendarDate, FixedClock};
// Import the difference command - Purpose: Produce a difference report
use operation_fingerprint::difference::{difference_compare_sides, difference_side_from_record};
// Import the hash command - Purpose: Produce a manifest
use operation_fingerprint::fingerprinting::{fingerprinting_run_hash_command, Services};
// Import the scanner - Purpose: Produce a scan report
use operation_fingerprint::repository_scanner::{repository_scanner_scan_repository, ScanOptions};
// Import the schema registry - Purpose: Validate documents
use operation_fingerprint::schema_registry::{schema_registry_names, schema_registry_validate};
// Import storage - Purpose: Read the committed example inputs from disk
use operation_fingerprint::storage_adapter::LocalStorage;

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: ONNX nodes and TensorFlow graph nodes are analyzed without any ONNX or TensorFlow software and agree with each other
fn test_graph_inputs_are_read() {
    // Create the services over the real files - Purpose: The fixtures are committed binary files
    let clock = FixedClock(CalendarDate { year: 2026, month: 12, day: 23 });
    // Bundle the boundaries - Purpose: The pipeline needs them
    let services = Services { storage: &LocalStorage, clock: &clock };
    // Hash the four graph files - Purpose: Read both formats
    let (manifest, _) = fingerprinting_run_hash_command(&["conformance/inputs/sample_resize_nearest.onnx".to_string(), "conformance/inputs/sample_resize_linear.onnx".to_string(), "conformance/inputs/sample_resize_nearest.pb".to_string(), "conformance/inputs/sample_resize_bilinear.pb".to_string()], &common_settings(), &services).unwrap();
    // Check there are four operations - Purpose: Constants and unknown nodes were not fingerprinted
    assert_eq!(manifest.fingerprints.len(), 4);
    // Read the hashes by location - Purpose: Compare across formats
    let hash = |name: &str| manifest.fingerprints.iter().find(|record| record.source_location.location.ends_with(name)).unwrap().specification_hash.clone();
    // Check the nearest pair agrees across formats - Purpose: One operation, two file formats
    assert_eq!(hash("resize_nearest.onnx"), hash("resize_nearest.pb"));
    // Check the bilinear pair agrees across formats - Purpose: Same
    assert_eq!(hash("resize_linear.onnx"), hash("resize_bilinear.pb"));
    // Check that nearest and bilinear differ - Purpose: Real differences are kept
    assert_ne!(hash("resize_nearest.onnx"), hash("resize_linear.onnx"));
    // Check the unknown node warnings - Purpose: Never skip silently
    assert_eq!(manifest.warnings.iter().filter(|warning| warning.warning_code == "unknown_library_call").count(), 2);
    // Check malformed bytes - Purpose: Reported as unparseable, not a crash
    assert_eq!(operation_fingerprint::graph_parsers::graph_parsers_onnx_parse(&[0x0a, 0xff], "bad.onnx").warnings[0].warning_code, "unparseable_operation");
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: SQL window statistics, Spark style, CTEs and unsupported syntax are handled
fn test_sql_inputs_are_read() {
    // Fingerprint a population z-score and a sample z-score - Purpose: Differ in the degrees of freedom
    let population = common_fingerprint("a.sql", "SELECT (price - AVG(price) OVER ()) / STDDEV_POP(price) OVER () AS scaled FROM orders");
    // Fingerprint the sample form - Purpose: STDDEV_SAMP means ddof one
    let sample = common_fingerprint("b.sql", "WITH base AS (SELECT * FROM orders) SELECT (cost - avg(cost) OVER ()) / stddev_samp(cost) OVER () AS scaled FROM base");
    // Check the drift - Purpose: Same type, ddof zero against one
    let report = difference_compare_sides(&difference_side_from_record(&population.records[0]), &difference_side_from_record(&sample.records[0]), &common_settings().alias_table, "minhash");
    // Check it - Purpose: Named parameter
    assert_eq!((report.verdict.as_str(), report.parameter_differences[0].parameter_name.as_str()), ("parameter_drift", "delta_degrees_of_freedom"));
    // Check a function the alias table knows - Purpose: log1p is a log transform
    assert_eq!(common_fingerprint("c.sql", "SELECT log1p(amount) AS logged FROM orders").records[0].operation_description.operation_type, "log_transform");
    // Check an unknown function - Purpose: Unclassified with a note, never a crash
    let unknown = common_fingerprint("d.sql", "SELECT mystery(amount) + 1 AS value FROM orders");
    // Check it - Purpose: Unclassified and noted
    assert_eq!((unknown.records[0].operation_description.recognition_source.as_str(), unknown.records[0].warnings[0].warning_code.as_str()), ("unclassified", "unknown_library_call"));
    // Check partitioned windows differ from whole-table windows - Purpose: A partition changes the meaning
    let partitioned = common_fingerprint("e.sql", "SELECT (price - AVG(price) OVER (PARTITION BY region)) / STDDEV_POP(price) OVER (PARTITION BY region) AS scaled FROM orders");
    // Compare - Purpose: Different hashes
    assert_ne!(partitioned.records[0].specification_hash, population.records[0].specification_hash);
}

// Mark as a test - Purpose: Run under the test harness
#[test]
// Define the test - Purpose: Every document the tool writes validates against its published schema
fn test_outputs_validate_against_schemas() {
    // Create the services over the real files - Purpose: Use the committed examples
    let clock = FixedClock(CalendarDate { year: 2026, month: 12, day: 23 });
    // Bundle the boundaries - Purpose: The pipeline needs them
    let services = Services { storage: &LocalStorage, clock: &clock };
    // Create the settings - Purpose: Fixed date
    let settings = common_settings();
    // Produce a manifest - Purpose: The hash output
    let (manifest, _) = fingerprinting_run_hash_command(&["conformance/inputs".to_string()], &settings, &services).unwrap();
    // Validate it - Purpose: Schema fingerprint_manifest
    schema_registry_validate("fingerprint_manifest", &canonical_json_value(&manifest)).unwrap();
    // Validate every record and description alone - Purpose: The smaller schemas work too
    for record in &manifest.fingerprints { schema_registry_validate("fingerprint_record", &canonical_json_value(record)).unwrap(); schema_registry_validate("operation_description", &canonical_json_value(&record.operation_description)).unwrap(); }
    // Validate every warning - Purpose: Schema warning_record
    for warning in &manifest.warnings { schema_registry_validate("warning_record", &canonical_json_value(warning)).unwrap(); }
    // Produce a scan report - Purpose: The scan output
    let report = repository_scanner_scan_repository("conformance/inputs", &ScanOptions::default(), &settings, &services).unwrap();
    // Validate it - Purpose: Schema scan_report
    schema_registry_validate("scan_report", &canonical_json_value(&report)).unwrap();
    // Produce a difference report - Purpose: The diff output
    let diff = difference_compare_sides(&difference_side_from_record(&manifest.fingerprints[0]), &difference_side_from_record(&manifest.fingerprints[1]), &settings.alias_table, "minhash");
    // Validate it - Purpose: Schema difference_report
    schema_registry_validate("difference_report", &canonical_json_value(&diff)).unwrap();
    // Validate the starter alias table - Purpose: Schema alias_table
    schema_registry_validate("alias_table", &canonical_json_value(&settings.alias_table)).unwrap();
    // Validate an error response - Purpose: Schema error_response
    schema_registry_validate("error_response", &operation_fingerprint::error_model::error_model_build_response(&operation_fingerprint::error_model::error_model_input("x"))).unwrap();
    // Validate a waiver file and a configuration file - Purpose: The remaining schemas
    schema_registry_validate("waiver_file", &serde_json::json!({"waivers": [{"waiver_identifier": "w", "owner": "team", "expires_at": "2027-01-01"}]})).unwrap();
    // Validate a configuration - Purpose: Schema configuration_file
    schema_registry_validate("configuration_file", &serde_json::json!({"threshold": 0.9, "similarity_method": "both"})).unwrap();
    // Check that invalid documents are refused - Purpose: A waiver without an owner breaks its schema
    assert!(schema_registry_validate("waiver_file", &serde_json::json!({"waivers": [{"waiver_identifier": "w", "owner": "", "expires_at": "2027-01-01"}]})).is_err());
    // Check an unknown schema name - Purpose: Configuration error
    assert!(schema_registry_validate("no_such_schema", &serde_json::json!({})).is_err());
    // Check that eleven schemas are published - Purpose: One per document type plus the shared pieces
    assert_eq!(schema_registry_names().len(), 11);
}
