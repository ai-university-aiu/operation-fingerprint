// Import the map type - Purpose: Hold recognized parameters sorted
use std::collections::BTreeMap;
// Import the statistic setting reader - Purpose: Read the degrees of freedom of a recognized standard deviation
use crate::normalization::statistics::normalization_statistic_setting;
// Import the constant text rule - Purpose: Write recognized constants canonically
use crate::normalization::values::normalization_value_text;
// Import the tree helpers - Purpose: Walk and compare trees
use crate::syntax_tree::{syntax_tree_canonical_text, syntax_tree_preorder, SyntaxNode};

// Derive debugging for the result - Purpose: Ease testing
#[derive(Clone, Debug)]
// Define the structure called RecognizedPattern - Purpose: Carry what the recognizer decided
pub struct RecognizedPattern {
    // Field holding the operation type - Purpose: Name the recognized operation
    pub operation_type: String,
    // Field holding the parameters - Purpose: The settings found in the arithmetic
    pub parameters: BTreeMap<String, String>,
    // Field holding the state mode - Purpose: Learned statistics against fixed constants
    pub state_mode: String,
}

// Define a function called pattern_recognizer_is_statistic with a node, a name and an operand - Purpose: Check that a node is one named statistic of the given operand
fn pattern_recognizer_is_statistic(node: &SyntaxNode, name: &str, operand: &SyntaxNode) -> bool {
    // Return true when kind, name and operand all match - Purpose: The same data feeds the statistic
    node.kind == "statistic" && node.value == name && node.children.first().map(syntax_tree_canonical_text) == Some(syntax_tree_canonical_text(operand))
}

// Define a function called pattern_recognizer_match_z_score with a division node - Purpose: Recognize subtract the mean, divide by the standard deviation
fn pattern_recognizer_match_z_score(node: &SyntaxNode) -> Option<RecognizedPattern> {
    // Read the numerator and denominator - Purpose: The two sides of the division
    let (numerator, denominator) = (node.children.first()?, node.children.get(1)?);
    // Check the numerator is a subtraction - Purpose: Value minus center
    if numerator.kind != "binary" || numerator.value != "subtract" || numerator.children.len() != 2 { return None; }
    // Name the value and the center - Purpose: Clearer code below
    let (value, center) = (&numerator.children[0], &numerator.children[1]);
    // Create the parameter map - Purpose: Collect what we learn
    let mut parameters = BTreeMap::new();
    // Conditional block: mean and standard deviation computed from the data - Purpose: Dynamic statistics
    if pattern_recognizer_is_statistic(center, "mean", value) {
        // Find the standard deviation and the epsilon - Purpose: Either bare or plus a constant
        let (deviation, epsilon) = if denominator.kind == "binary" && denominator.value == "add" && denominator.children.len() == 2 {
            // Pick the statistic and the constant among the two operands - Purpose: Sorting may have put either first
            let position = denominator.children.iter().position(|child| child.kind == "statistic")?;
            // Return the statistic and the other operand text - Purpose: The epsilon
            (&denominator.children[position], denominator.children.get(1 - position).filter(|other| other.kind == "number").map(normalization_value_text)?)
        // Conditional block: otherwise the denominator is the statistic itself - Purpose: No guard value
        } else { (denominator, "0".to_string()) };
        // Check the deviation - Purpose: It must be a standard deviation of the same data
        if !pattern_recognizer_is_statistic(deviation, "std", value) { return None; }
        // Record the settings - Purpose: Same names the alias table uses
        parameters.insert("with_mean".to_string(), "true".to_string());
        // Record the second flag - Purpose: Same names the alias table uses
        parameters.insert("with_standard_deviation".to_string(), "true".to_string());
        // Record the degrees of freedom - Purpose: Population or sample
        parameters.insert("delta_degrees_of_freedom".to_string(), normalization_statistic_setting(deviation, "delta_degrees_of_freedom")?);
        // Record the epsilon - Purpose: The guard against division by zero
        parameters.insert("epsilon".to_string(), epsilon);
        // Return the pattern - Purpose: Recognized
        return Some(RecognizedPattern { operation_type: "z_score_normalize".to_string(), parameters, state_mode: "dynamic_statistics".to_string() });
    }
    // Conditional block: constants for the mean and deviation - Purpose: Frozen statistics
    if center.kind == "number" && denominator.kind == "number" {
        // Record the fixed mean - Purpose: The frozen number
        parameters.insert("mean".to_string(), normalization_value_text(center));
        // Record the fixed deviation - Purpose: The frozen number
        parameters.insert("standard_deviation".to_string(), normalization_value_text(denominator));
        // Return the pattern - Purpose: Recognized
        return Some(RecognizedPattern { operation_type: "z_score_normalize".to_string(), parameters, state_mode: "frozen_statistics".to_string() });
    }
    // Return nothing - Purpose: Not a z-score
    None
}

// Define a function called pattern_recognizer_match_min_max with a division node - Purpose: Recognize subtract the minimum, divide by the range
fn pattern_recognizer_match_min_max(node: &SyntaxNode) -> Option<RecognizedPattern> {
    // Read the two sides - Purpose: Numerator and denominator
    let (numerator, denominator) = (node.children.first()?, node.children.get(1)?);
    // Check both are subtractions - Purpose: Value minus minimum, and maximum minus minimum
    if numerator.value != "subtract" || denominator.value != "subtract" || numerator.children.len() != 2 || denominator.children.len() != 2 { return None; }
    // Name the value - Purpose: The data being scaled
    let value = &numerator.children[0];
    // Check every statistic - Purpose: Minimum of the value, maximum of the value, minimum again
    if !(pattern_recognizer_is_statistic(&numerator.children[1], "min", value) && pattern_recognizer_is_statistic(&denominator.children[0], "max", value) && pattern_recognizer_is_statistic(&denominator.children[1], "min", value)) { return None; }
    // Create the parameters - Purpose: Scaling into zero to one
    let parameters = BTreeMap::from([("feature_range".to_string(), "[0,1]".to_string())]);
    // Return the pattern - Purpose: Recognized
    Some(RecognizedPattern { operation_type: "min_max_scale".to_string(), parameters, state_mode: "dynamic_statistics".to_string() })
}

// Define a function called pattern_recognizer_recognize_operation with a normalized tree - Purpose: Recognize hand-written arithmetic
pub fn pattern_recognizer_recognize_operation(tree: &SyntaxNode) -> Option<RecognizedPattern> {
    // Create the node list - Purpose: Visit every node in reading order
    let mut visited = Vec::new();
    // Fill the list - Purpose: Fixed order
    syntax_tree_preorder(tree, &mut visited);
    // Loop block: for each division node, try the patterns - Purpose: Both patterns are divisions
    for node in visited.into_iter().filter(|node| node.kind == "binary" && node.value == "divide") {
        // Try z-score first - Purpose: First pattern in the Pseudocode
        if let Some(pattern) = pattern_recognizer_match_z_score(node) { return Some(pattern); }
        // Try min-max second - Purpose: Second pattern in the Pseudocode
        if let Some(pattern) = pattern_recognizer_match_min_max(node) { return Some(pattern); }
    }
    // Return nothing - Purpose: No pattern found
    None
}
