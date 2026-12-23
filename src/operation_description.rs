// Import the serde traits - Purpose: Read and write the description as JSON
use serde::{Deserialize, Serialize};
// Import the ordered map - Purpose: Keep parameter names sorted so canonical text is stable
use std::collections::BTreeMap;

// Derive the usual traits for an input item - Purpose: Allow copying, comparing, and JSON conversion
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
// Define the structure called InputSchemaItem - Purpose: Describe one input of an operation
pub struct InputSchemaItem {
    // Field holding the role - Purpose: Say what the input is for, such as value or mean
    pub input_role: String,
    // Field holding the data type - Purpose: Say what kind of data it is
    pub data_type: String,
}

// Derive the usual traits for the description - Purpose: Allow copying, comparing, and JSON conversion
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
// Define the structure called OperationDescription - Purpose: Be the canonical description that the specification hash covers
pub struct OperationDescription {
    // Field holding the operation type - Purpose: Name the operation in whole words
    pub operation_type: String,
    // Field holding the modality - Purpose: Say what kind of data it works on
    pub modality: String,
    // Field holding the input schema - Purpose: List the inputs sorted by role
    pub input_schema: Vec<InputSchemaItem>,
    // Field holding the parameters - Purpose: Hold normalized settings under canonical names
    pub parameters: BTreeMap<String, String>,
    // Field holding the state mode - Purpose: Say whether learned numbers are involved
    pub state_mode: String,
    // Field holding the recognition source - Purpose: Explain how the operation type was decided
    pub recognition_source: String,
}

// Define a function called operation_description_sort_inputs with a description - Purpose: Keep the input schema in its canonical order
pub fn operation_description_sort_inputs(description: &mut OperationDescription) {
    // Sort the input items - Purpose: Make the canonical text independent of discovery order
    description.input_schema.sort();
}

// Define a function called operation_description_default_inputs - Purpose: Provide the single value input used when nothing more is known
pub fn operation_description_default_inputs() -> Vec<InputSchemaItem> {
    // Return one item named value of unknown type - Purpose: Match what static reading of code can know
    vec![InputSchemaItem { input_role: "value".to_string(), data_type: "unknown".to_string() }]
}
