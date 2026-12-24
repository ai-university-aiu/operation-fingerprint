// Import the strict JSON checker - Purpose: Refuse a repeated key before the document is read
use crate::strict_json_checking::strict_json_checking_check_text;
// Import the serde traits - Purpose: Read the alias table from JSON data
use serde::{Deserialize, Serialize};
// Import the ordered map - Purpose: Keep every map sorted for stable output
use std::collections::{BTreeMap, BTreeSet};
// Import the error helpers - Purpose: Report conflicts as configuration errors
use crate::error_model::{error_model_configuration, Outcome};
// Import the tree type - Purpose: Read call arguments from the tree
use crate::syntax_tree::SyntaxNode;
// Import the value rules - Purpose: Normalize argument text the same way everywhere
use crate::normalization::values::{normalization_normalize_text_value, normalization_value_text};

// Embed the starter table file - Purpose: Let the program run with no other files, while the data stays a plain JSON file in the repository
const STARTER_ALIAS_TABLE_TEXT: &str = include_str!("../alias_tables/starter_alias_table.json");

// Define a function called alias_table_default_data_count - Purpose: Supply the serde default for the count of leading data arguments
fn alias_table_default_data_count() -> usize {
    // Return one - Purpose: Most functions take the data first
    1
}

// Derive the usual traits for an entry - Purpose: Allow copying and JSON conversion
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
// Define the structure called AliasEntry - Purpose: Map one library call to one operation type
pub struct AliasEntry {
    // Field holding the library name - Purpose: Identify the call, such as sklearn.preprocessing.StandardScaler
    pub library_name: String,
    // Field holding the operation type - Purpose: The whole-word name shared by equivalent calls
    pub operation_type: String,
    // Field holding the modality - Purpose: Say what kind of data it works on
    pub modality: String,
    // Field holding the state mode - Purpose: Say whether learned numbers are involved
    pub state_mode: String,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default)]
    // Field holding the renames - Purpose: Map library parameter names to canonical names
    pub parameter_renames: BTreeMap<String, String>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default)]
    // Field holding the defaults - Purpose: Fill unspecified settings so equal behavior gives equal text
    pub default_parameters: BTreeMap<String, String>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default)]
    // Field holding the drift hints - Purpose: Explain what differing values mean
    pub drift_hints: BTreeMap<String, BTreeMap<String, String>>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default)]
    // Field holding positional parameter names - Purpose: Name arguments given without keywords
    pub positional_parameters: Vec<String>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default = "alias_table_default_data_count")]
    // Field holding the count of leading data arguments - Purpose: Tell data arguments from settings
    pub data_argument_count: usize,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default)]
    // Field holding the ignored parameters - Purpose: Skip settings that never change the result
    pub ignored_parameters: Vec<String>,
    // Apply the serde rule below to the next item - Purpose: Control how this item is read from and written to JSON
    #[serde(default)]
    // Field holding the value renames - Purpose: Map library constants to canonical option names
    pub value_renames: BTreeMap<String, String>,
}

// Derive the usual traits for the table - Purpose: Allow copying and JSON conversion
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
// Define the structure called AliasTable - Purpose: Hold the versioned list of entries
pub struct AliasTable {
    // Field holding the version - Purpose: Record which table decided operation types
    pub alias_table_version: String,
    // Field holding the entries - Purpose: The editable data
    pub entries: Vec<AliasEntry>,
}

// Define a function called alias_table_check_conflicts with a table - Purpose: Stop the run when two entries share a library name
pub fn alias_table_check_conflicts(table: &AliasTable) -> Outcome<()> {
    // Create a set of seen names - Purpose: Detect repeats
    let mut seen = BTreeSet::new();
    // Loop block: for each entry, check its name - Purpose: Examine every entry
    for entry in &table.entries {
        // Conditional block: if the name was seen before, then fail - Purpose: Raise alias_conflict as a configuration error
        if !seen.insert(entry.library_name.clone()) {
            // Return the error - Purpose: Name the conflicting library
            return Err(error_model_configuration(&format!("alias_conflict: more than one entry has library_name {}", entry.library_name)));
        }
    }
    // Return success - Purpose: The table is consistent
    Ok(())
}

// Define a function called alias_table_parse with a text - Purpose: Read and check an alias table from JSON text
pub fn alias_table_parse(text: &str) -> Outcome<AliasTable> {
    // Refuse a repeated key - Purpose: A repeat in an alias table is a mistake or tampering and must not be silently resolved
    strict_json_checking_check_text(text).map_err(|message| error_model_configuration(&format!("alias table is not valid: {message}")))?;
    // Parse the JSON - Purpose: Turn text into a table
    let table: AliasTable = serde_json::from_str(text).map_err(|error| error_model_configuration(&format!("alias table is not valid: {error}")))?;
    // Check for conflicts - Purpose: Enforce the one-name-one-entry rule
    alias_table_check_conflicts(&table)?;
    // Return the table - Purpose: Hand the caller a checked table
    Ok(table)
}

// Define a function called alias_table_starter - Purpose: Load the starter table that ships with the tool
pub fn alias_table_starter() -> AliasTable {
    // Parse the embedded text - Purpose: The shipped file is tested to be valid, so failure would be a build fault
    alias_table_parse(STARTER_ALIAS_TABLE_TEXT).expect("the starter alias table must be valid")
}

// Define a function called alias_table_merge with a base table and extra tables - Purpose: Combine tables and check for conflicts across them
pub fn alias_table_merge(base: AliasTable, extras: Vec<AliasTable>) -> Outcome<AliasTable> {
    // Create the merged table starting from the base - Purpose: Keep the base version label
    let mut merged = base;
    // Loop block: for each extra table, append its entries and version - Purpose: Include every user table
    for extra in extras {
        // Append the entries - Purpose: Extend the table
        merged.entries.extend(extra.entries);
        // Extend the version label - Purpose: Show that user tables are in effect
        merged.alias_table_version = format!("{}+{}", merged.alias_table_version, extra.alias_table_version);
    }
    // Check the merged table - Purpose: Two tables must not define the same library name
    alias_table_check_conflicts(&merged)?;
    // Sort the entries by library name - Purpose: Make listing and lookup stable
    merged.entries.sort_by(|left, right| left.library_name.cmp(&right.library_name));
    // Return the merged table - Purpose: Hand it to the caller
    Ok(merged)
}

// Define a function called alias_table_find with a table and a name - Purpose: Look up one library name
pub fn alias_table_find<'a>(table: &'a AliasTable, library_name: &str) -> Option<&'a AliasEntry> {
    // Return the entry with that name, if any - Purpose: Exact match on the qualified name
    table.entries.iter().find(|entry| entry.library_name == library_name)
}

// Define a function called alias_table_find_by_operation with a table and an operation type - Purpose: Find the entry that gives hints for a type
pub fn alias_table_find_by_operation<'a>(table: &'a AliasTable, operation_type: &str) -> Vec<&'a AliasEntry> {
    // Return every entry of that type - Purpose: Let drift hints come from any entry of the type
    table.entries.iter().filter(|entry| entry.operation_type == operation_type).collect()
}

// Define a function called alias_table_extract_parameters with an entry and a call node - Purpose: Turn call arguments into canonical named settings
pub fn alias_table_extract_parameters(entry: &AliasEntry, call: &SyntaxNode) -> BTreeMap<String, String> {
    // Create the result map - Purpose: Collect canonical parameters
    let mut parameters = BTreeMap::new();
    // Loop block: for each argument node, name and store it - Purpose: Read positional and keyword arguments alike
    for argument in &call.children {
        // Compute the original name for this argument - Purpose: Positional arguments are named by position
        let original_name = alias_table_argument_name(entry, argument);
        // Conditional block: skip data arguments - Purpose: The data being transformed is not a setting
        let Some(original_name) = original_name else { continue };
        // Rename to the canonical name - Purpose: Make library spellings agree
        let canonical_name = entry.parameter_renames.get(&original_name).cloned().unwrap_or(original_name.clone());
        // Conditional block: skip ignored settings - Purpose: Settings that never change the result must not affect the hash
        if entry.ignored_parameters.contains(&original_name) || entry.ignored_parameters.contains(&canonical_name) {
            // Continue with the next argument - Purpose: Leave it out
            continue;
        }
        // Compute the value text - Purpose: Canonical constant text
        let raw_value = argument.children.first().map(normalization_value_text).unwrap_or_default();
        // Apply value renames - Purpose: Map library constants to option names
        let value = entry.value_renames.get(&raw_value).cloned().unwrap_or(raw_value);
        // Store the parameter - Purpose: Keep it in the sorted map
        parameters.insert(canonical_name, value);
    }
    // Loop block: for each default, fill gaps - Purpose: Equal behavior must give equal text
    for (name, value) in &entry.default_parameters {
        // Insert only when missing - Purpose: Explicit settings win
        parameters.entry(name.clone()).or_insert_with(|| normalization_normalize_text_value(value));
    }
    // Return the parameters - Purpose: Hand them to the caller
    parameters
}

// Define a function called alias_table_argument_name with an entry and an argument node - Purpose: Find the original name of one argument, or none for data
fn alias_table_argument_name(entry: &AliasEntry, argument: &SyntaxNode) -> Option<String> {
    // Conditional block: keyword arguments carry their own name - Purpose: Use it directly
    if argument.kind == "keyword" {
        // Return the keyword name - Purpose: Name the setting
        return Some(argument.value.clone());
    }
    // Parse the position - Purpose: Positional arguments store their index as text
    let position: usize = argument.value.parse().unwrap_or(0);
    // Conditional block: leading arguments are data - Purpose: Skip them
    if position < entry.data_argument_count {
        // Return none - Purpose: Not a setting
        return None;
    }
    // Compute the index among settings - Purpose: Look up the positional name
    let setting_index = position - entry.data_argument_count;
    // Return the listed name or a generated one - Purpose: Never drop an unnamed setting silently
    Some(entry.positional_parameters.get(setting_index).cloned().unwrap_or_else(|| format!("argument_{position}")))
}
