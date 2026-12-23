// Import the map type - Purpose: Remember which placeholder each name received
use std::collections::BTreeMap;
// Import the tree type - Purpose: Rewrite names inside trees
use crate::syntax_tree::SyntaxNode;

// Define a function called normalization_rename_inner with a node, a map and a counter - Purpose: Replace each name by a placeholder in reading order
fn normalization_rename_inner(node: &mut SyntaxNode, names: &mut BTreeMap<String, String>) {
    // Conditional block: if the node introduces or uses a variable, then rename it - Purpose: Only variable-like nodes carry author-chosen names
    if matches!(node.kind.as_str(), "variable" | "parameter" | "star_parameter" | "double_star_parameter") {
        // Compute the next placeholder number - Purpose: Numbers follow first appearance
        let next_number = names.len();
        // Look up or create the placeholder - Purpose: Reuse the same text for every later use of the same name
        let placeholder = names.entry(node.value.clone()).or_insert_with(|| format!("placeholder_{next_number}")).clone();
        // Store the placeholder - Purpose: Hide the author's spelling
        node.value = placeholder;
    }
    // Loop block: for each child, rename inside it - Purpose: Visit the whole tree in reading order
    for child in node.children.iter_mut() {
        // Rename the child - Purpose: Recurse
        normalization_rename_inner(child, names);
    }
}

// Define a function called normalization_rename_identifiers with a tree - Purpose: Make renamed copies identical
pub fn normalization_rename_identifiers(mut tree: SyntaxNode) -> SyntaxNode {
    // Create the name map - Purpose: Track placeholders
    let mut names = BTreeMap::new();
    // Rename everything - Purpose: Strip author spelling
    normalization_rename_inner(&mut tree, &mut names);
    // Return the tree - Purpose: Hand it to the caller
    tree
}
