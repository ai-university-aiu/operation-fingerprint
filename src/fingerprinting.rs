// Import the clock - Purpose: Waiver expiry depends on today's date, which is injected
use crate::clock::{clock_parse_date, Clock};
// Import the settings - Purpose: Limits, the alias table and waivers
use crate::configuration::Settings;
// Import the error helpers - Purpose: Report unreadable files
use crate::error_model::Outcome;
// Import the record types - Purpose: Build fingerprint records and warnings
use crate::fingerprint_record::{fingerprint_record_sort, fingerprint_record_warning, FingerprintManifest, FingerprintRecord, SourceLocation, WarningRecord};
// Import the graph parsers - Purpose: Read TensorFlow and ONNX files
use crate::graph_parsers::{graph_parsers_onnx_parse, graph_parsers_tensorflow_parse};
// Import the hashing functions - Purpose: Compute the two hashes and the identifier
use crate::hashing::{hashing_compute_fingerprint_identifier, hashing_compute_specification_hash, hashing_compute_syntax_tree_hash};
// Import the normalization entry point - Purpose: Reduce each candidate to its canonical description
use crate::normalization::normalization_normalize_operation;
// Import the candidate types - Purpose: Read parser output
use crate::operation_candidate::{OperationCandidate, ParsedFile};
// Import the parsers - Purpose: Read Python and SQL
use crate::python_parser::python_parser_parse;
// Import structured_query_parser_parse from crate - Purpose: Make the named items usable in this file
use crate::structured_query_parser::structured_query_parser_parse;
// Import the similarity function - Purpose: Build the similarity vector
use crate::similarity::similarity_compute_vector;
// Import the storage trait - Purpose: Read files only through the adapter
use crate::storage_adapter::StorageAdapter;
// Import the tree measures - Purpose: Enforce limits against hostile input
use crate::syntax_tree::{syntax_tree_depth, syntax_tree_node_count};
// Import the waiver functions - Purpose: Find and apply waivers
use crate::waiver::{waiver_apply_waivers, waiver_extract_comment_waivers, Waiver};
// Import the set type - Purpose: Report each unknown graph operation once
use std::collections::BTreeMap;

// Define the structure called Services - Purpose: Bundle the two boundaries the pipeline touches so tests can replace them
pub struct Services<'a> {
    // Field holding the storage adapter - Purpose: The only way to read files
    pub storage: &'a dyn StorageAdapter,
    // Field holding the clock - Purpose: The only way to learn the date
    pub clock: &'a dyn Clock,
}

// Derive debugging for the result - Purpose: Ease testing
#[derive(Clone, Debug, Default)]
// Define the structure called FileResult - Purpose: Carry the records and warnings of one file
pub struct FileResult {
    // Field holding the records - Purpose: The fingerprints found
    pub records: Vec<FingerprintRecord>,
    // Field holding the warnings - Purpose: Everything the tool could not understand
    pub warnings: Vec<WarningRecord>,
}

// Define a function called fingerprinting_choose_language with a location - Purpose: Pick the parser by file name
pub fn fingerprinting_choose_language(location: &str) -> &'static str {
    // Read the lowercase extension - Purpose: File names decide the language
    let extension = location.rsplit('.').next().unwrap_or("").to_lowercase();
    // Conditional block: choose by extension - Purpose: Four supported languages
    match extension.as_str() { "py" => "python", "sql" => "structured_query_language", "pb" => "tensorflow_graph", "onnx" => "onnx_graph", _ => "unsupported" }
}

// Define a function called fingerprinting_nesting_depth with a text and its comment marker - Purpose: Measure bracket nesting and operator chains before parsing hostile text
fn fingerprinting_nesting_depth(text: &str, comment_marker: &str) -> usize {
    // Create the counters - Purpose: Bracket depth, links in the current chain, and the largest of both
    let (mut current, mut chain, mut deepest) = (0usize, 0usize, 0usize);
    // Loop block: for each line, drop the comment and read the characters - Purpose: Rows of dashes in comments are not operators
    for line in text.lines() {
        // Cut the comment off - Purpose: Comments carry no structure
        let code = line.split(comment_marker).next().unwrap_or("");
        // Loop block: for each character, track brackets and chains - Purpose: Cheap upper bound on parser recursion
        for character in code.chars() {
            // Conditional block: choose by character - Purpose: Brackets deepen, separators end a chain, operators extend it
            match character {
                // Arm for openers - Purpose: Deeper nesting and call chains both lean the tree
                '(' | '[' | '{' => { current += 1; chain += 1; deepest = deepest.max(current).max(chain); }
                // Arm for closers - Purpose: Shallower nesting
                ')' | ']' | '}' => current = current.saturating_sub(1),
                // Arm for separators - Purpose: A sibling expression starts
                ',' | ';' | ':' => chain = 0,
                // Arm for operators and dots - Purpose: A long unbroken chain makes a deep left-leaning tree
                '+' | '-' | '*' | '/' | '%' | '|' | '&' | '^' | '<' | '>' | '.' => { chain += 1; deepest = deepest.max(chain); }
                // Arm for everything else - Purpose: No effect
                _ => {}
            }
        }
        // Conditional block: a line end outside brackets ends the statement - Purpose: Reset the chain
        if current == 0 { chain = 0; }
    }
    // Return the deepest level - Purpose: Compare against the limit
    deepest
}

// Define a function called fingerprinting_warning with the parts of a warning - Purpose: Build a warning with its location
fn fingerprinting_warning(code: &str, severity: &str, message: &str, location: &str, language: &str, start_line: usize, end_line: usize) -> WarningRecord {
    // Return the warning - Purpose: One place builds them all
    fingerprint_record_warning(code, severity, message, Some(SourceLocation { location: location.to_string(), start_line, end_line, language: language.to_string() }))
}

// Define a function called fingerprinting_fingerprint_candidate with a candidate - Purpose: Turn one parsed operation into its fingerprint record
pub fn fingerprinting_fingerprint_candidate(candidate: &OperationCandidate, location: &str, language: &str, settings: &Settings) -> (FingerprintRecord, bool) {
    // Normalize the candidate - Purpose: Strip spelling differences and decide the operation type
    let normalized = normalization_normalize_operation(candidate.tree.clone(), &settings.alias_table);
    // Compute the specification hash - Purpose: Hash the meaning
    let specification_hash = hashing_compute_specification_hash(&normalized.description);
    // Compute the syntax tree hash - Purpose: Hash the structure
    let syntax_tree_hash = hashing_compute_syntax_tree_hash(&normalized.tree);
    // Build the source location - Purpose: Say where it lives
    let source_location = SourceLocation { location: location.to_string(), start_line: candidate.start_line, end_line: candidate.end_line, language: language.to_string() };
    // Build the warnings of the record - Purpose: Unknown library calls are reported, never hidden
    let warnings: Vec<WarningRecord> = normalized.unknown_library_call.iter().map(|call| fingerprint_record_warning("unknown_library_call", "note", &format!("the library call {call} is not in the alias table"), Some(source_location.clone()))).collect();
    // Remember whether the operation was classified - Purpose: Graph files only keep classified nodes
    let classified = normalized.description.recognition_source != "unclassified";
    // Return the record - Purpose: Hand it to the caller
    (FingerprintRecord { fingerprint_identifier: hashing_compute_fingerprint_identifier(&specification_hash, &syntax_tree_hash), operation_description: normalized.description, specification_hash, syntax_tree_hash, similarity_vector: similarity_compute_vector(&normalized.tree), source_location, waivers: Vec::new(), warnings }, classified)
}

// Define a function called fingerprinting_parse with a language, bytes and a location - Purpose: Run the parser for one language, after the text checks
fn fingerprinting_parse(language: &str, bytes: &[u8], location: &str, settings: &Settings, result: &mut FileResult) -> Option<(ParsedFile, String)> {
    // Conditional block: graph files are binary - Purpose: No text decoding for them
    if language == "tensorflow_graph" { return Some((graph_parsers_tensorflow_parse(bytes, location), String::new())); }
    // Conditional block: ONNX files are binary - Purpose: No text decoding for them
    if language == "onnx_graph" { return Some((graph_parsers_onnx_parse(bytes, location), String::new())); }
    // Decode as UTF-8, removing a byte-order mark - Purpose: Python and SQL are read as text
    let Ok(text) = String::from_utf8(bytes.to_vec()) else { result.warnings.push(fingerprinting_warning("encoding_error", "warning", "the file is not valid UTF-8 text", location, language, 1, 1)); return None };
    // Remove the byte-order mark - Purpose: It is not part of the code
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text).to_string();
    // Conditional block: too deeply nested text is refused - Purpose: Hostile input protection
    if fingerprinting_nesting_depth(&text, if language == "python" { "#" } else { "--" }) > settings.maximum_tree_depth { result.warnings.push(fingerprinting_warning("unparseable_operation", "warning", "the text nests brackets or chains operators more deeply than maximum_tree_depth allows", location, language, 1, 1)); return None; }
    // Parse by language - Purpose: Python or SQL
    let parsed = if language == "python" { python_parser_parse(&text, location) } else { structured_query_parser_parse(&text, location) };
    // Return the parse and the text - Purpose: The text is needed for waiver comments
    Some((parsed, text))
}

// Define a function called fingerprinting_fingerprint_bytes with a location, bytes, settings and services - Purpose: Fingerprint already-read bytes, which the web service shares
pub fn fingerprinting_fingerprint_bytes(location: &str, bytes: &[u8], settings: &Settings, services: &Services) -> FileResult {
    // Create the result - Purpose: Fill it below
    let mut result = FileResult::default();
    // Conditional block: oversized files are refused - Purpose: file_too_large warning
    if bytes.len() as u64 > settings.maximum_file_bytes { result.warnings.push(fingerprinting_warning("file_too_large", "warning", &format!("the file has {} bytes, more than maximum_file_bytes {}", bytes.len(), settings.maximum_file_bytes), location, "unknown", 1, 1)); return result; }
    // Choose the language - Purpose: By file name
    let language = fingerprinting_choose_language(location);
    // Conditional block: unsupported languages are reported - Purpose: Never skip silently
    if language == "unsupported" { result.warnings.push(fingerprinting_warning("unsupported_language", "warning", "no parser exists for this file type", location, "unknown", 1, 1)); return result; }
    // Parse - Purpose: Find the candidates
    let Some((parsed, text)) = fingerprinting_parse(language, bytes, location, settings, &mut result) else { return result };
    // Keep the parser's own warnings - Purpose: Unreadable files and similar
    result.warnings.extend(parsed.warnings);
    // Create the unknown graph operation tally - Purpose: One warning per distinct unknown operation
    let mut unknown_operations: BTreeMap<String, usize> = BTreeMap::new();
    // Loop block: for each candidate, report problems or fingerprint it - Purpose: The Pseudocode loop
    for candidate in &parsed.candidates {
        // Conditional block: candidates with problems are reported and skipped - Purpose: eval, reflection, unsupported constructs
        if !candidate.problems.is_empty() { for problem in &candidate.problems { result.warnings.push(fingerprinting_warning(&problem.warning_code, "warning", &problem.message, location, language, problem.line, problem.line)); } continue; }
        // Conditional block: oversized trees are reported and skipped - Purpose: Hostile input protection
        if syntax_tree_node_count(&candidate.tree) > settings.maximum_node_count || syntax_tree_depth(&candidate.tree) > settings.maximum_tree_depth { result.warnings.push(fingerprinting_warning("unparseable_operation", "warning", "the operation exceeds the node or depth limit", location, language, candidate.start_line, candidate.end_line)); continue; }
        // Fingerprint the candidate - Purpose: Normalize, hash, sketch
        let (record, classified) = fingerprinting_fingerprint_candidate(candidate, location, language, settings);
        // Conditional block: unclassified graph nodes are tallied, not fingerprinted - Purpose: Identical unknown nodes would otherwise look like duplicates
        if !classified && (language == "tensorflow_graph" || language == "onnx_graph") { *unknown_operations.entry(candidate.tree.children.first().map(|call| call.value.clone()).unwrap_or_default()).or_insert(0) += 1; continue; }
        // Add the record - Purpose: Keep it
        result.records.push(record);
    }
    // Loop block: for each unknown graph operation, warn once - Purpose: Never skip silently
    for (operation, count) in unknown_operations { result.warnings.push(fingerprinting_warning("unknown_library_call", "note", &format!("the graph operation {operation} is not in the alias table, and {count} node(s) of it were not fingerprinted"), location, language, 1, 1)); }
    // Apply waivers - Purpose: Source comments and the waiver file
    fingerprinting_apply_waivers(&mut result, &text, location, settings, services);
    // Sort the records and warnings - Purpose: Stable output
    fingerprint_record_sort(&mut result.records);
    // Sort the warnings - Purpose: Stable output
    result.warnings.sort();
    // Return the result - Purpose: Hand it to the caller
    result
}

// Define a function called fingerprinting_apply_waivers with the result, text, location, settings and services - Purpose: Gather and apply every waiver for one file
fn fingerprinting_apply_waivers(result: &mut FileResult, text: &str, location: &str, settings: &Settings, services: &Services) {
    // Decide today's date - Purpose: The option wins over the clock
    let today = settings.current_date.as_deref().and_then(clock_parse_date).unwrap_or_else(|| services.clock.clock_today());
    // Gather the waivers - Purpose: Comments carry their line, file waivers carry none
    let mut waivers: Vec<(Waiver, Option<usize>)> = waiver_extract_comment_waivers(text, location).into_iter().map(|(waiver, line)| (waiver, Some(line))).collect();
    // Add the file waivers - Purpose: They apply to every file
    waivers.extend(settings.waivers.iter().cloned().map(|waiver| (waiver, None)));
    // Apply them - Purpose: Mark records and warn about bad waivers
    let mut warnings = Vec::new();
    // Apply - Purpose: The Pseudocode function
    waiver_apply_waivers(&mut result.records, &mut warnings, &waivers, today, settings.maximum_waiver_days);
    // Keep only warnings for comment waivers of this file or file waivers once - Purpose: A bad file waiver is reported once per file it was tried on
    result.warnings.extend(warnings);
}

// Define a function called fingerprinting_fingerprint_file with a location, settings and services - Purpose: Read and fingerprint one file
pub fn fingerprinting_fingerprint_file(location: &str, settings: &Settings, services: &Services) -> Outcome<FileResult> {
    // Ask for the size first - Purpose: A huge object must not be pulled into memory only to be refused
    let size = services.storage.storage_adapter_size(location);
    // Conditional block: an oversized object is refused before reading - Purpose: The same file_too_large warning as for bytes already in memory
    if let Some(found) = size && found > settings.maximum_file_bytes {
        // Build the warning - Purpose: Say what was measured and the limit
        let warning = fingerprinting_warning("file_too_large", "warning", &format!("the file has {} bytes, more than maximum_file_bytes {}", found, settings.maximum_file_bytes), location, "unknown", 1, 1);
        // Return the result with only that warning - Purpose: Nothing was read
        return Ok(FileResult { records: Vec::new(), warnings: vec![warning] });
    }
    // Read the bytes through the adapter - Purpose: The only door to storage
    let bytes = services.storage.storage_adapter_read_bytes(location)?;
    // Return the fingerprints - Purpose: Shared with the web service
    Ok(fingerprinting_fingerprint_bytes(location, &bytes, settings, services))
}

// Define a function called fingerprinting_collect_inputs with inputs, settings and services - Purpose: Expand folders into supported files
pub fn fingerprinting_collect_inputs(inputs: &[String], settings: &Settings, services: &Services) -> Vec<String> {
    // Create the result - Purpose: Collect locations
    let mut locations = Vec::new();
    // Loop block: for each input, expand it - Purpose: Folders become their supported files, files stay
    for input in inputs {
        // Try listing as a folder - Purpose: A file path fails to list
        match services.storage.storage_adapter_list(input, &settings.ignore_patterns) {
            // Arm for folders - Purpose: Keep supported files only, as a scan does
            Ok(files) => locations.extend(files.into_iter().filter(|file| fingerprinting_choose_language(file) != "unsupported")),
            // Arm for non-folders - Purpose: Keep the input itself so unreadable files are reported
            Err(_) => locations.push(input.clone()),
        }
    }
    // Return the list - Purpose: Hand it to the caller
    locations
}

// Define a function called fingerprinting_run_hash_command with inputs, settings and services - Purpose: Write a fingerprint manifest for every input
pub fn fingerprinting_run_hash_command(inputs: &[String], settings: &Settings, services: &Services) -> Outcome<(FingerprintManifest, i32)> {
    // Create the collectors - Purpose: Records and warnings from all files
    let mut records = Vec::new();
    // Create the warning collector - Purpose: File-level warnings
    let mut warnings = Vec::new();
    // Loop block: for each location, fingerprint it - Purpose: The Pseudocode loop
    for location in fingerprinting_collect_inputs(inputs, settings, services) {
        // Fingerprint the file - Purpose: Unreadable files stop the run with exit code three
        let result = fingerprinting_fingerprint_file(&location, settings, services)?;
        // Keep the records - Purpose: They go into the manifest
        records.extend(result.records);
        // Keep the warnings - Purpose: They go into the manifest
        warnings.extend(result.warnings);
    }
    // Sort for stable output - Purpose: Independent of file order
    fingerprint_record_sort(&mut records);
    // Sort the warnings - Purpose: Independent of file order
    warnings.sort();
    // Decide the exit code - Purpose: One only when the gate option is on and an unparseable warning exists
    let escalated = settings.fail_on_unparseable && warnings.iter().any(|warning| warning.warning_code == "unparseable_operation" || warning.warning_code == "dynamic_reflection");
    // Build the manifest - Purpose: The file this command writes
    let manifest = FingerprintManifest { schema_version: "1".to_string(), tool_version: env!("CARGO_PKG_VERSION").to_string(), alias_table_version: settings.alias_table.alias_table_version.clone(), similarity_version: crate::similarity::SIMILARITY_VERSION.to_string(), generated_at: None, fingerprints: records, warnings };
    // Return the manifest and the exit code - Purpose: Formatting is chosen by the caller
    Ok((manifest, if escalated { 1 } else { 0 }))
}
