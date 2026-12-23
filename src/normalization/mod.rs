// Declare the constants module - Purpose: Canonical text of numbers and strings
pub mod constants;
// Declare the values module - Purpose: Canonical text of argument nodes
pub mod values;
// Declare the inlining module - Purpose: Copy propagation of single assignments
pub mod inlining;
// Declare the ordering module - Purpose: Commutative operand sorting
pub mod ordering;
// Declare the renaming module - Purpose: Identifier placeholders
pub mod renaming;
// Declare the statistics module - Purpose: Canonical statistics
pub mod statistics;

// Import the map type - Purpose: Hold parameters
use std::collections::BTreeMap;
// Import the alias table - Purpose: Resolve library calls
use crate::alias_table::{alias_table_extract_parameters, alias_table_find, AliasTable};
// Import the hashing function - Purpose: Unclassified operations are described by their structure hash
use crate::hashing::hashing_compute_syntax_tree_hash;
// Import the description types - Purpose: Build the canonical description
use crate::operation_description::{operation_description_default_inputs, operation_description_sort_inputs, OperationDescription};
// Import the pattern recognizer - Purpose: Recognize hand-written arithmetic
use crate::pattern_recognizer::pattern_recognizer_recognize_operation;
// Import the tree helpers - Purpose: Walk trees
use crate::syntax_tree::{syntax_tree_find_all, SyntaxNode};

// Derive debugging for the result - Purpose: Ease testing
#[derive(Clone, Debug)]
// Define the structure called NormalizedOperation - Purpose: Carry everything normalization decides
pub struct NormalizedOperation {
    // Field holding the description - Purpose: The canonical meaning
    pub description: OperationDescription,
    // Field holding the normalized tree - Purpose: What the structural hash and similarity read
    pub tree: SyntaxNode,
    // Field holding an unknown library call, if any - Purpose: Lets the caller emit an unknown_library_call warning
    pub unknown_library_call: Option<String>,
}

// Define a function called normalization_normalize_tree_constants with a tree - Purpose: Give equal constants equal text inside the tree
fn normalization_normalize_tree_constants(mut tree: SyntaxNode) -> SyntaxNode {
    // Conditional block: if the node is a number or string, then normalize its text - Purpose: 1e-7 and 0.0000001 become one text
    if tree.kind == "number" || tree.kind == "string" { tree.value = constants::normalization_normalize_constant(&tree.kind, &tree.value); }
    // Normalize the children - Purpose: Cover the whole tree
    tree.children = tree.children.into_iter().map(normalization_normalize_tree_constants).collect();
    // Return the tree - Purpose: Hand it to the caller
    tree
}

// Define a function called normalization_normalize_tree with a raw tree - Purpose: Run every tree rewrite in the fixed order
pub fn normalization_normalize_tree(tree: SyntaxNode) -> SyntaxNode {
    // Canonicalize statistics - Purpose: Library and method forms agree
    let tree = statistics::normalization_canonicalize_statistics(tree);
    // Inline single assignments - Purpose: Steps and one-line forms agree
    let tree = inlining::normalization_inline_single_assignments(tree);
    // Normalize constants - Purpose: Equal numbers agree
    let tree = normalization_normalize_tree_constants(tree);
    // Rename identifiers - Purpose: Names never matter
    let tree = renaming::normalization_rename_identifiers(tree);
    // Sort commutative operands - Purpose: Operand order never matters
    ordering::normalization_sort_commutative_operands(tree)
}

// Define a function called normalization_guess_state_mode with a tree - Purpose: Decide the state mode of an operation with no alias entry
fn normalization_guess_state_mode(tree: &SyntaxNode) -> &'static str {
    // Conditional block: if the tree computes statistics from its input, then it is dynamic - Purpose: Numbers computed from whatever data arrives
    if !syntax_tree_find_all(tree, "statistic").is_empty() { return "dynamic_statistics"; }
    // Conditional block: if the tree uses fixed numbers, then it is frozen - Purpose: Numbers fixed in advance
    if !syntax_tree_find_all(tree, "number").is_empty() { return "frozen_statistics"; }
    // Return stateless - Purpose: No learned numbers at all
    "stateless"
}

// Define a function called normalization_normalize_operation with a raw tree and the alias table - Purpose: Produce the canonical description of one operation
pub fn normalization_normalize_operation(raw_tree: SyntaxNode, table: &AliasTable) -> NormalizedOperation {
    // Normalize the tree - Purpose: Strip spelling differences
    let tree = normalization_normalize_tree(raw_tree);
    // Collect the library calls in reading order - Purpose: The alias table decides by them
    let calls = syntax_tree_find_all(&tree, "library_call");
    // Find the first call known to the table - Purpose: The Pseudocode takes the first resolved call
    let resolved = calls.iter().find_map(|call| alias_table_find(table, &call.value).map(|entry| (entry, *call)));
    // Create the unknown call note - Purpose: Report calls the table does not know
    let mut unknown_library_call = None;
    // Conditional block: if an alias entry matched, then build from it - Purpose: Library equivalents share one description
    let (operation_type, modality, mut parameters, state_mode, source) = if let Some((entry, call)) = resolved {
        // Return the entry's values - Purpose: The alias table decides
        (entry.operation_type.clone(), entry.modality.clone(), alias_table_extract_parameters(entry, call), entry.state_mode.clone(), "alias_table")
    // Conditional block: otherwise try the pattern recognizer - Purpose: Hand-written arithmetic
    } else if let Some(pattern) = pattern_recognizer_recognize_operation(&tree) {
        // Return the pattern's values - Purpose: Recognized by arithmetic
        (pattern.operation_type, "tabular".to_string(), pattern.parameters, pattern.state_mode, "pattern_recognizer")
    // Conditional block: otherwise it is unclassified - Purpose: Never lose an operation, describe it by structure
    } else {
        // Remember the first unknown call - Purpose: Report it
        unknown_library_call = calls.first().map(|call| call.value.clone());
        // Describe by the structure hash - Purpose: Two unclassified operations are equal only if their normalized structure is equal
        let parameters = BTreeMap::from([("normalized_structure".to_string(), hashing_compute_syntax_tree_hash(&tree))]);
        // Return the unclassified values - Purpose: Whole-word fallback name from the Pseudocode
        ("unclassified_function".to_string(), "unknown".to_string(), parameters, normalization_guess_state_mode(&tree).to_string(), "unclassified")
    };
    // Normalize parameter values - Purpose: Every value is canonical text
    for value in parameters.values_mut() { *value = values::normalization_normalize_text_value(value); }
    // Build the description - Purpose: The canonical meaning
    let mut description = OperationDescription { operation_type, modality, input_schema: operation_description_default_inputs(), parameters, state_mode, recognition_source: source.to_string() };
    // Sort the inputs - Purpose: Canonical order
    operation_description_sort_inputs(&mut description);
    // Return the result - Purpose: Hand it to the caller
    NormalizedOperation { description, tree, unknown_library_call }
}
