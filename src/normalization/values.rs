// Import the tree type - Purpose: Turn constant-like nodes into text
use crate::syntax_tree::{syntax_tree_canonical_text, SyntaxNode};
// Import the constant rules - Purpose: Share one canonical text rule
use super::constants::{normalization_normalize_constant, normalization_normalize_number_text};

// Define a function called normalization_normalize_text_value with a raw text - Purpose: Canonicalize defaults written as plain text in the alias table
pub fn normalization_normalize_text_value(raw: &str) -> String {
    // Conditional block: if the text reads as a number, then use the number rule - Purpose: Make defaults agree with parsed constants
    if raw.trim().parse::<f64>().is_ok() {
        // Return the canonical number text - Purpose: One text per number
        return normalization_normalize_number_text(raw);
    }
    // Return the string rule result - Purpose: Lowercase option names and trim
    normalization_normalize_constant("string", raw)
}

// Define a function called normalization_value_text with a node - Purpose: Turn any argument node into one canonical text
pub fn normalization_value_text(node: &SyntaxNode) -> String {
    // Conditional block: choose by kind - Purpose: Handle constants, collections, names, and everything else
    match node.kind.as_str() {
        // Arm for numbers, strings, booleans and none - Purpose: Use the constant rules
        "number" | "string" | "boolean" | "none" => normalization_normalize_constant(&node.kind, &node.value),
        // Arm for qualified names such as library constants - Purpose: Keep the full dotted name for value renaming
        "qualified_name" => node.value.clone(),
        // Arm for lists and tuples - Purpose: Write them the same way so a tuple equals a list
        "list" | "tuple" => format!("[{}]", node.children.iter().map(normalization_value_text).collect::<Vec<_>>().join(",")),
        // Arm for everything else - Purpose: Keep dynamic expressions visible instead of hiding them
        _ => format!("expression:{}", syntax_tree_canonical_text(node)),
    }
}
