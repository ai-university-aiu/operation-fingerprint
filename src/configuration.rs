// Import the strict JSON checker - Purpose: Refuse a repeated key before the document is read
use crate::strict_json_checking::strict_json_checking_check_bytes;
// Import the serde traits - Purpose: Read the configuration file as JSON
use serde::{Deserialize, Serialize};
// Import the alias table helpers - Purpose: Load and merge alias tables
use crate::alias_table::{alias_table_merge, alias_table_parse, alias_table_starter, AliasTable};
// Import the error helpers - Purpose: Report bad settings as configuration errors
use crate::error_model::{error_model_configuration, error_model_schema, Outcome};
// Import the storage trait - Purpose: Read files through the one door
use crate::storage_adapter::StorageAdapter;
// Import the waiver helpers - Purpose: Load the waiver file
use crate::waiver::{waiver_parse_file, Waiver};

// Derive the usual traits for a settings layer - Purpose: Allow copying, JSON conversion and defaults
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
// Refuse unknown keys - Purpose: A misspelled setting is a configuration error, never silently ignored
#[serde(deny_unknown_fields)]
// Define the structure called ConfigurationFile - Purpose: Be both the configuration file and the layer made from command line options
pub struct ConfigurationFile {
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the threshold - Purpose: The near-duplicate score
    pub threshold: Option<f64>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the similarity method - Purpose: minhash, simhash or both
    pub similarity_method: Option<String>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the file size limit - Purpose: Larger files give file_too_large
    pub maximum_file_bytes: Option<u64>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the ignore patterns - Purpose: Paths a scan skips
    pub ignore_patterns: Option<Vec<String>>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the alias table locations - Purpose: Tables that extend the starter table
    pub alias_table_locations: Option<Vec<String>>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the waiver file location - Purpose: Where waivers are kept
    pub waiver_file_location: Option<String>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the longest waiver - Purpose: No waiver lasts longer
    pub maximum_waiver_days: Option<i64>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the exact duplicate gate - Purpose: Fail on unwaived exact duplicates
    pub fail_on_exact_duplicate: Option<bool>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the near duplicate gate - Purpose: Fail on unwaived near duplicates
    pub fail_on_near_duplicate: Option<bool>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the unparseable gate - Purpose: Fail on unparseable operations
    pub fail_on_unparseable: Option<bool>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the depth limit - Purpose: Hostile input protection
    pub maximum_tree_depth: Option<usize>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the node limit - Purpose: Hostile input protection
    pub maximum_node_count: Option<usize>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the starter table switch - Purpose: Let a team replace the starter table entirely
    pub use_starter_alias_table: Option<bool>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field holding the date override - Purpose: Fix the current date for reproducible runs
    pub current_date: Option<String>,
}

// Derive debugging for the settings - Purpose: Ease testing
#[derive(Clone, Debug)]
// Define the structure called Settings - Purpose: Hold every resolved setting and the loaded tables
pub struct Settings {
    // Field holding the threshold - Purpose: The near-duplicate score
    pub threshold: f64,
    // Field holding the similarity method - Purpose: minhash, simhash or both
    pub similarity_method: String,
    // Field holding the file size limit - Purpose: Larger files give file_too_large
    pub maximum_file_bytes: u64,
    // Field holding the ignore patterns - Purpose: Paths a scan skips
    pub ignore_patterns: Vec<String>,
    // Field holding the longest waiver - Purpose: No waiver lasts longer
    pub maximum_waiver_days: i64,
    // Field holding the exact duplicate gate - Purpose: Fail on unwaived exact duplicates
    pub fail_on_exact_duplicate: bool,
    // Field holding the near duplicate gate - Purpose: Fail on unwaived near duplicates
    pub fail_on_near_duplicate: bool,
    // Field holding the unparseable gate - Purpose: Fail on unparseable operations
    pub fail_on_unparseable: bool,
    // Field holding the depth limit - Purpose: Hostile input protection
    pub maximum_tree_depth: usize,
    // Field holding the node limit - Purpose: Hostile input protection
    pub maximum_node_count: usize,
    // Field holding the date override - Purpose: Fix the current date
    pub current_date: Option<String>,
    // Field holding the alias table in effect - Purpose: Decide operation types
    pub alias_table: AliasTable,
    // Field holding the file waivers - Purpose: Waivers loaded from the waiver file
    pub waivers: Vec<Waiver>,
}

// Define a function called configuration_defaults - Purpose: Provide the built-in defaults, the lowest layer
pub fn configuration_defaults() -> Settings {
    // Return the defaults - Purpose: Values from the Specification and the Refinement document
    Settings { threshold: 0.85, similarity_method: "minhash".to_string(), maximum_file_bytes: 1_000_000, ignore_patterns: [".git", "target", "node_modules", "__pycache__", ".venv", ".tox"].iter().map(|text| text.to_string()).collect(), maximum_waiver_days: 180, fail_on_exact_duplicate: false, fail_on_near_duplicate: false, fail_on_unparseable: false, maximum_tree_depth: 200, maximum_node_count: 100_000, current_date: None, alias_table: alias_table_starter(), waivers: Vec::new() }
}

// Define a function called configuration_apply_layer with settings and a layer - Purpose: Let a higher layer override a lower one
fn configuration_apply_layer(settings: &mut Settings, layer: &ConfigurationFile) {
    // Override each present value - Purpose: Fixed order of precedence
    if let Some(value) = layer.threshold { settings.threshold = value; }
    // Override the method - Purpose: Higher layer wins
    if let Some(value) = &layer.similarity_method { settings.similarity_method = value.clone(); }
    // Override the file size limit - Purpose: Higher layer wins
    if let Some(value) = layer.maximum_file_bytes { settings.maximum_file_bytes = value; }
    // Override the ignore patterns - Purpose: Higher layer wins
    if let Some(value) = &layer.ignore_patterns { settings.ignore_patterns = value.clone(); }
    // Override the waiver days - Purpose: Higher layer wins
    if let Some(value) = layer.maximum_waiver_days { settings.maximum_waiver_days = value; }
    // Override the gates - Purpose: Higher layer wins
    if let Some(value) = layer.fail_on_exact_duplicate { settings.fail_on_exact_duplicate = value; }
    // Override the near gate - Purpose: Higher layer wins
    if let Some(value) = layer.fail_on_near_duplicate { settings.fail_on_near_duplicate = value; }
    // Override the unparseable gate - Purpose: Higher layer wins
    if let Some(value) = layer.fail_on_unparseable { settings.fail_on_unparseable = value; }
    // Override the limits - Purpose: Higher layer wins
    if let Some(value) = layer.maximum_tree_depth { settings.maximum_tree_depth = value; }
    // Override the node limit - Purpose: Higher layer wins
    if let Some(value) = layer.maximum_node_count { settings.maximum_node_count = value; }
    // Override the date - Purpose: Higher layer wins
    if let Some(value) = &layer.current_date { settings.current_date = Some(value.clone()); }
}

// Define a function called configuration_validate with settings - Purpose: Reject impossible settings with exit code two
fn configuration_validate(settings: &Settings) -> Outcome<()> {
    // Conditional block: the threshold must lie between zero and one - Purpose: It is a score
    if !(0.0..=1.0).contains(&settings.threshold) { return Err(error_model_configuration("threshold must be between 0 and 1")); }
    // Conditional block: the method must be known - Purpose: Only three methods exist
    if !["minhash", "simhash", "both"].contains(&settings.similarity_method.as_str()) { return Err(error_model_configuration("similarity_method must be minhash, simhash or both")); }
    // Conditional block: a date override must be a real date - Purpose: Waiver rules depend on it
    if let Some(date) = &settings.current_date && crate::clock::clock_parse_date(date).is_none() { return Err(error_model_configuration("current_date must be written as year-month-day")); }
    // Return success - Purpose: Settings are usable
    Ok(())
}

// Define a function called configuration_load with storage, a configuration location, a command line layer, alias table locations and a waiver file - Purpose: Merge defaults, file and options in that order and load the tables
pub fn configuration_load(storage: &dyn StorageAdapter, configuration_location: Option<&str>, command_layer: &ConfigurationFile) -> Outcome<Settings> {
    // Start from the defaults - Purpose: Lowest layer
    let mut settings = configuration_defaults();
    // Create the alias location list - Purpose: File locations first, then options
    let mut alias_locations: Vec<String> = Vec::new();
    // Create the waiver location - Purpose: Options win over the file
    let mut waiver_location: Option<String> = None;
    // Conditional block: if a configuration file is named, then read and apply it - Purpose: Middle layer
    if let Some(location) = configuration_location {
        // Read the file - Purpose: Failures are location errors
        let bytes = storage.storage_adapter_read_bytes(location)?;
        // Refuse a repeated key - Purpose: A repeat in a configuration file is a mistake or tampering
        strict_json_checking_check_bytes(&bytes).map_err(|message| error_model_schema(&format!("the configuration file is not valid: {message}")))?;
        // Parse it - Purpose: Unknown keys are schema errors
        let file: ConfigurationFile = serde_json::from_slice(&bytes).map_err(|error| error_model_schema(&format!("the configuration file is not valid: {error}")))?;
        // Apply it - Purpose: Override the defaults
        configuration_apply_layer(&mut settings, &file);
        // Remember its tables - Purpose: Load them below
        alias_locations.extend(file.alias_table_locations.clone().unwrap_or_default());
        // Remember its waiver file - Purpose: Load it below
        waiver_location = file.waiver_file_location.clone();
        // Remember the starter switch - Purpose: Applied below
        if file.use_starter_alias_table == Some(false) { settings.alias_table.entries.clear(); }
    }
    // Apply the command line layer - Purpose: Highest layer
    configuration_apply_layer(&mut settings, command_layer);
    // Add the option tables - Purpose: Options extend the file's list
    alias_locations.extend(command_layer.alias_table_locations.clone().unwrap_or_default());
    // Let the option waiver file win - Purpose: Options beat the file
    if command_layer.waiver_file_location.is_some() { waiver_location = command_layer.waiver_file_location.clone(); }
    // Validate the settings - Purpose: Reject impossible values early
    configuration_validate(&settings)?;
    // Conditional block: the starter table may be switched off - Purpose: Teams may replace it
    if command_layer.use_starter_alias_table == Some(false) { settings.alias_table.entries.clear(); }
    // Load and merge the extra alias tables - Purpose: Teams extend the table without a release
    let mut extras = Vec::new();
    // Loop block: for each location, read and parse a table - Purpose: Conflicts are configuration errors
    for location in &alias_locations { extras.push(alias_table_parse(&String::from_utf8_lossy(&storage.storage_adapter_read_bytes(location)?))?); }
    // Merge the tables - Purpose: Check conflicts across tables
    settings.alias_table = alias_table_merge(settings.alias_table.clone(), extras)?;
    // Conditional block: if a waiver file is named, then load it - Purpose: File waivers
    if let Some(location) = waiver_location { settings.waivers = waiver_parse_file(&String::from_utf8_lossy(&storage.storage_adapter_read_bytes(&location)?))?; }
    // Return the settings - Purpose: Hand them to the caller
    Ok(settings)
}
