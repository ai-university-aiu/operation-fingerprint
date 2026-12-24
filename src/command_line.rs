// Import the argument parser - Purpose: Turn the command line into typed options
use clap::{Args, Parser, Subcommand};
// Import the clock trait - Purpose: Inject the date
use crate::clock::Clock;
// Import the configuration - Purpose: Merge settings
use crate::configuration::{configuration_load, ConfigurationFile, Settings};
// Import the difference command - Purpose: The diff command
use crate::difference::difference_run_diff_command;
// Import the error helpers - Purpose: Map errors to exit codes
use crate::error_model::{error_model_configuration, error_model_exit_code, error_model_schema, Outcome, OperationFingerprintError};
// Import the pipeline - Purpose: The hash command
use crate::fingerprinting::{fingerprinting_run_hash_command, Services};
// Import observability - Purpose: Logs and the summary line
use crate::observability::{observability_log, observability_summary, Counters};
// Import the report writers - Purpose: Render every format
use crate::report_writer::{report_writer_aliases, report_writer_difference, report_writer_emit, report_writer_manifest, report_writer_scan};
// Import the scanner - Purpose: The scan_repository command
use crate::repository_scanner::{repository_scanner_scan_repository, ScanOptions};
// Import the schema registry - Purpose: The validate_manifest command
use crate::schema_registry::{schema_registry_detect, schema_registry_validate};
// Import the strict JSON checker - Purpose: Refuse a repeated key before the document is read
use crate::strict_json_checking::strict_json_checking_check_bytes;
// Import the storage trait - Purpose: Read and write through the adapter
use crate::storage_adapter::StorageAdapter;
// Import the writing trait - Purpose: Replaceable output streams
use std::io::Write;

// Derive the parser traits for the shared options - Purpose: Options every command accepts
#[derive(Args, Debug, Default)]
// Rename the options to snake case - Purpose: The Specification names them like --output_format
#[command(rename_all = "snake_case")]
// Define the structure called SharedOptions - Purpose: Hold the options every command shares
pub struct SharedOptions {
    // Apply the command line rule below to the next item - Purpose: Control how this option is named and parsed
    #[arg(long, global = true)]
    // Option for the output format - Purpose: json, text, dot or sarif
    pub output_format: Option<String>,
    // Apply the command line rule below to the next item - Purpose: Control how this option is named and parsed
    #[arg(long, global = true)]
    // Option for the output location - Purpose: Where to write
    pub out: Option<String>,
    // Apply the command line rule below to the next item - Purpose: Control how this option is named and parsed
    #[arg(long, global = true)]
    // Option for the configuration file - Purpose: Settings from a file
    pub configuration: Option<String>,
    // Apply the command line rule below to the next item - Purpose: Control how this option is named and parsed
    #[arg(long, global = true)]
    // Option for extra alias tables - Purpose: Extend the starter table
    pub alias_table: Vec<String>,
    // Apply the command line rule below to the next item - Purpose: Control how this option is named and parsed
    #[arg(long, global = true)]
    // Option for the waiver file - Purpose: Known duplicates
    pub waiver_file: Option<String>,
    // Apply the command line rule below to the next item - Purpose: Control how this option is named and parsed
    #[arg(long, global = true)]
    // Option for the log level - Purpose: error, warning, information or debug
    pub log_level: Option<String>,
    // Apply the command line rule below to the next item - Purpose: Control how this option is named and parsed
    #[arg(long, global = true)]
    // Option for the current date - Purpose: Fix the date for reproducible runs
    pub current_date: Option<String>,
    // Apply the command line rule below to the next item - Purpose: Control how this option is named and parsed
    #[arg(long, global = true)]
    // Option to drop the starter table - Purpose: Let a team replace it
    pub no_starter_alias_table: bool,
}

// Derive the parser traits for the scan options - Purpose: Options only the scan command accepts
#[derive(Args, Debug)]
// Rename the options to snake case - Purpose: Match the Specification
#[command(rename_all = "snake_case")]
// Define the structure called ScanArguments - Purpose: Hold the scan options
pub struct ScanArguments {
    // Argument for the folder - Purpose: What to scan
    pub root: String,
    // Apply the command line rule below to the next item - Purpose: Control how this option is named and parsed
    #[arg(long)]
    // Option for the threshold - Purpose: Near-duplicate score
    pub threshold: Option<f64>,
    // Apply the command line rule below to the next item - Purpose: Control how this option is named and parsed
    #[arg(long)]
    // Option for the method - Purpose: minhash, simhash or both
    pub similarity_method: Option<String>,
    // Apply the command line rule below to the next item - Purpose: Control how this option is named and parsed
    #[arg(long)]
    // Option for the baseline - Purpose: Compare against an earlier manifest
    pub baseline_manifest: Option<String>,
    // Apply the command line rule below to the next item - Purpose: Control how this option is named and parsed
    #[arg(long)]
    // Option for the path list - Purpose: Limit the scan to changed files
    pub only_paths_listed_in: Option<String>,
    // Apply the command line rule below to the next item - Purpose: Control how this option is named and parsed
    #[arg(long)]
    // Flag for the exact gate - Purpose: Fail on exact duplicates
    pub fail_on_exact_duplicate: bool,
    // Apply the command line rule below to the next item - Purpose: Control how this option is named and parsed
    #[arg(long)]
    // Flag for the near gate - Purpose: Fail on near duplicates
    pub fail_on_near_duplicate: bool,
    // Apply the command line rule below to the next item - Purpose: Control how this option is named and parsed
    #[arg(long)]
    // Flag for the unparseable gate - Purpose: Fail on unparseable operations
    pub fail_on_unparseable: bool,
}

// Derive the parser traits for the commands - Purpose: One variant per command
#[derive(Subcommand, Debug)]
// Rename the commands to snake case - Purpose: scan_repository, not scan-repository
#[command(rename_all = "snake_case")]
// Define the enumeration called Command - Purpose: Name every command
pub enum Command {
    // Variant for hash - Purpose: Write a fingerprint manifest
    Hash { #[arg(required = true)] inputs: Vec<String>, #[arg(long)] fail_on_unparseable: bool },
    // Variant for diff - Purpose: Compare two inputs
    Diff { left: String, right: String, #[arg(long)] show_parameters: bool },
    // Variant for scan_repository - Purpose: Find duplicates across a folder
    ScanRepository(ScanArguments),
    // Variant for validate_manifest - Purpose: Check a document against its schema
    ValidateManifest { document: String, #[arg(long)] schema_name: Option<String> },
    // Variant for list_aliases - Purpose: Show the alias table in effect
    ListAliases,
    // Variant for serve - Purpose: Named in the Specification, not built in 0.1.0
    Serve,
}

// Derive the parser traits for the program - Purpose: The top-level argument structure
#[derive(Parser, Debug)]
// Describe the program - Purpose: Help text and version
#[command(name = "operation_fingerprint", version, about = "Fingerprints operations in preprocessing code and model graphs so duplicates are caught before merge", rename_all = "snake_case")]
// Define the structure called Arguments - Purpose: Hold the command and the shared options
pub struct Arguments {
    // Apply the command line rule below to the next item - Purpose: Control how this option is named and parsed
    #[command(subcommand)]
    // The command - Purpose: What to do
    pub command: Command,
    // Apply the command line rule below to the next item - Purpose: Control how this option is named and parsed
    #[command(flatten)]
    // The shared options - Purpose: Flattened so they may follow any command
    pub shared: SharedOptions,
}

// Define a function called command_line_layer with the arguments - Purpose: Turn options into the highest settings layer
fn command_line_layer(arguments: &Arguments) -> ConfigurationFile {
    // Start from the shared options - Purpose: Every command has them
    let shared = &arguments.shared;
    // Create the layer - Purpose: Only options that were given become values
    let mut layer = ConfigurationFile { alias_table_locations: if shared.alias_table.is_empty() { None } else { Some(shared.alias_table.clone()) }, waiver_file_location: shared.waiver_file.clone(), current_date: shared.current_date.clone(), use_starter_alias_table: if shared.no_starter_alias_table { Some(false) } else { None }, ..ConfigurationFile::default() };
    // Conditional block: command specific options - Purpose: Hash and scan carry gates
    match &arguments.command {
        // Arm for hash - Purpose: One gate
        Command::Hash { fail_on_unparseable, .. } => layer.fail_on_unparseable = fail_on_unparseable.then_some(true),
        // Arm for scan - Purpose: Threshold, method and three gates
        Command::ScanRepository(scan) => { layer.threshold = scan.threshold; layer.similarity_method = scan.similarity_method.clone(); layer.fail_on_exact_duplicate = scan.fail_on_exact_duplicate.then_some(true); layer.fail_on_near_duplicate = scan.fail_on_near_duplicate.then_some(true); layer.fail_on_unparseable = scan.fail_on_unparseable.then_some(true); }
        // Arm for the rest - Purpose: No extra options
        _ => {}
    }
    // Return the layer - Purpose: Hand it to the loader
    layer
}

// Define a function called command_line_dispatch with the arguments, settings and services - Purpose: Run one command and return its rendered text and exit code
fn command_line_dispatch(arguments: &Arguments, settings: &Settings, services: &Services, counters: &mut Counters) -> Outcome<(String, i32)> {
    // Read the output format - Purpose: json unless stated
    let format = arguments.shared.output_format.clone().unwrap_or_else(|| "json".to_string());
    // Conditional block: choose by command - Purpose: The dispatcher of the Pseudocode
    match &arguments.command {
        // Arm for hash - Purpose: Manifest and exit code
        Command::Hash { inputs, .. } => { let (manifest, code) = fingerprinting_run_hash_command(inputs, settings, services)?; counters.operations_fingerprinted = manifest.fingerprints.len(); counters.warnings_emitted = manifest.warnings.len(); Ok((report_writer_manifest(&manifest, &format)?, code)) }
        // Arm for diff - Purpose: Report and exit code
        Command::Diff { left, right, show_parameters } => { let (report, code) = difference_run_diff_command(left, right, settings, services)?; Ok((report_writer_difference(&report, &format, *show_parameters)?, code)) }
        // Arm for scan_repository - Purpose: Report and gate
        Command::ScanRepository(scan) => { let options = ScanOptions { baseline_manifest: scan.baseline_manifest.clone(), only_paths_listed_in: scan.only_paths_listed_in.clone() }; let report = repository_scanner_scan_repository(&scan.root, &options, settings, services)?; counters.files_scanned = report.files_scanned; counters.operations_fingerprinted = report.operations_found; counters.warnings_emitted = report.warnings.len(); counters.findings_reported = report.findings.len(); let code = if report.verdict == "fail" { 1 } else { 0 }; Ok((report_writer_scan(&report, &format)?, code)) }
        // Arm for validate_manifest - Purpose: Exit zero when valid, two when not
        Command::ValidateManifest { document, schema_name } => command_line_validate_manifest(document, schema_name.as_deref(), services),
        // Arm for list_aliases - Purpose: Show the table in effect
        Command::ListAliases => Ok((report_writer_aliases(&settings.alias_table, &format)?, 0)),
        // Arm for serve - Purpose: Honest refusal, the web service is not built in 0.1.0
        Command::Serve => Err(error_model_configuration("the serve command is not built in version 0.1.0")),
    }
}

// Define a function called command_line_finish with an error and a stream - Purpose: Print a short message and return the exit code
fn command_line_finish(error: &OperationFingerprintError, standard_error: &mut dyn Write) -> i32 {
    // Print one short line - Purpose: Never a stack trace, never a secret
    let _ = writeln!(standard_error, "operation_fingerprint: error: {error}");
    // Return the mapped exit code - Purpose: Follow the table of the Specification
    error_model_exit_code(error.kind)
}

// Define a function called command_line_execute with the arguments, boundaries and streams - Purpose: Run the whole program and return the exit code
pub fn command_line_execute(argv: &[String], storage: &dyn StorageAdapter, clock: &dyn Clock, standard_output: &mut dyn Write, standard_error: &mut dyn Write) -> i32 {
    // Record the start time - Purpose: run_duration_milliseconds counter
    let started = std::time::Instant::now();
    // Parse the arguments - Purpose: Usage errors exit with code two
    let arguments = match Arguments::try_parse_from(argv) {
        // Arm for success - Purpose: Continue
        Ok(arguments) => arguments,
        // Arm for failure - Purpose: Help and version exit zero, everything else two
        Err(error) => { let code = if error.use_stderr() { 2 } else { 0 }; let _ = if code == 0 { write!(standard_output, "{error}") } else { write!(standard_error, "{error}") }; return code; }
    };
    // Read the log level - Purpose: Default to information so every run ends with a summary line
    let level = arguments.shared.log_level.clone().unwrap_or_else(|| "information".to_string());
    // Conditional block: reject unknown levels and formats - Purpose: Configuration errors exit with code two
    if crate::observability::observability_level_rank(&level).is_none() || !["json", "text", "dot", "sarif"].contains(&arguments.shared.output_format.as_deref().unwrap_or("json")) { return command_line_finish(&error_model_configuration("log_level must be error, warning, information or debug, and output_format must be json, text, dot or sarif"), standard_error); }
    // Load the settings - Purpose: Defaults, file and options
    let settings = match configuration_load(storage, arguments.shared.configuration.as_deref(), &command_line_layer(&arguments)) { Ok(settings) => settings, Err(error) => return command_line_finish(&error, standard_error) };
    // Create the counters - Purpose: Observability
    let mut counters = Counters::default();
    // Create the services - Purpose: The two boundaries
    let services = Services { storage, clock };
    // Run the command and write its output - Purpose: Failures map to exit codes
    let result = command_line_dispatch(&arguments, &settings, &services, &mut counters).and_then(|(text, code)| report_writer_emit(&text, arguments.shared.out.as_deref(), storage, standard_output).map(|_| code));
    // Decide the exit code - Purpose: Errors print one short line
    let code = match result { Ok(code) => code, Err(error) => command_line_finish(&error, standard_error) };
    // Log the debug line - Purpose: Detail for those who ask
    observability_log(standard_error, &level, "debug", "command_line", &format!("command finished with exit code {code}"));
    // Log the summary - Purpose: Every run ends with one line
    observability_summary(standard_error, &level, &counters, started.elapsed().as_millis(), code);
    // Return the exit code - Purpose: The process exit status
    code
}

// Define a function called command_line_validate_manifest with a document location, an optional schema name and the services - Purpose: Check one JSON document against its published schema
fn command_line_validate_manifest(document: &str, schema_name: Option<&str>, services: &Services) -> Outcome<(String, i32)> {
    // Read the document bytes - Purpose: Check them before they are parsed
    let bytes = services.storage.storage_adapter_read_bytes(document)?;
    // Refuse a repeated key - Purpose: A repeat in a manifest is a mistake or tampering
    strict_json_checking_check_bytes(&bytes).map_err(|message| error_model_schema(&format!("{document} is not valid JSON: {message}")))?;
    // Parse the document - Purpose: Schema errors exit with code two
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|error| error_model_schema(&format!("{document} is not valid JSON: {error}")))?;
    // Choose the schema name - Purpose: The option wins, otherwise the shape decides
    let name = schema_name.map(|given| given.to_string()).or_else(|| schema_registry_detect(&value).map(|found| found.to_string())).ok_or_else(|| error_model_schema("the schema of the document could not be detected, so name it with --schema_name"))?;
    // Validate the document - Purpose: Any problem exits with code two
    schema_registry_validate(&name, &value)?;
    // Return the success line - Purpose: Exit code zero
    Ok((format!("{{\"schema_name\": \"{name}\", \"valid\": true}}\n"), 0))
}
