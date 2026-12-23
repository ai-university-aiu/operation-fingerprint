// Import the map type - Purpose: Track assignments and replacements by name
use std::collections::BTreeMap;
// Import the tree type - Purpose: Rewrite trees
use crate::syntax_tree::SyntaxNode;

// Define a function called normalization_count_assignments with a node and a map - Purpose: Count how many times each name is bound anywhere
fn normalization_count_assignments(node: &SyntaxNode, counts: &mut BTreeMap<String, usize>) {
    // Conditional block: parameters bind their names - Purpose: A parameter is already one binding
    if matches!(node.kind.as_str(), "parameter" | "star_parameter" | "double_star_parameter") { *counts.entry(node.value.clone()).or_insert(0) += 1; }
    // Conditional block: collect target names of assignments and loops - Purpose: Every binding site counts
    let targets: Vec<&SyntaxNode> = match node.kind.as_str() { "assign" => node.children.iter().take(node.children.len().saturating_sub(1)).collect(), "augmented_assign" | "for" => node.children.iter().take(1).collect(), "generator" => node.children.iter().take(1).collect(), _ => Vec::new() };
    // Loop block: for each target, count the variables inside it - Purpose: Tuple targets bind several names
    for target in targets { let mut stack = vec![target]; while let Some(current) = stack.pop() { if current.kind == "variable" { *counts.entry(current.value.clone()).or_insert(0) += 1; } stack.extend(current.children.iter()); } }
    // Loop block: for each child, count inside it - Purpose: Visit the whole tree
    for child in &node.children { normalization_count_assignments(child, counts); }
}

// Define a function called normalization_substitute with a node and the replacements - Purpose: Replace variable uses by their single assigned value
fn normalization_substitute(node: SyntaxNode, replacements: &BTreeMap<String, SyntaxNode>) -> SyntaxNode {
    // Conditional block: a variable with a known value is replaced - Purpose: Copy propagation
    if node.kind == "variable" { if let Some(value) = replacements.get(&node.value) { return value.clone(); } }
    // Rebuild with substituted children - Purpose: Cover the whole tree
    SyntaxNode { kind: node.kind, value: node.value, children: node.children.into_iter().map(|child| normalization_substitute(child, replacements)).collect() }
}

// Define a function called normalization_inline_single_assignments with an operation tree - Purpose: Make a value computed in steps equal the same value computed in one expression
pub fn normalization_inline_single_assignments(tree: SyntaxNode) -> SyntaxNode {
    // Count the bindings - Purpose: Only names bound exactly once are safe to replace
    let mut counts = BTreeMap::new();
    // Fill the counts - Purpose: Walk the tree
    normalization_count_assignments(&tree, &mut counts);
    // Create the replacements and the kept statements - Purpose: Process the top-level statements in order
    let (mut replacements, mut kept) = (BTreeMap::new(), Vec::new());
    // Loop block: for each top-level child in order, substitute or record it - Purpose: Later statements see earlier values
    for child in tree.children {
        // Substitute known values - Purpose: Replace earlier single assignments
        let child = normalization_substitute(child, &replacements);
        // Conditional block: a single-variable assignment bound once is recorded and dropped - Purpose: Its value moves to the places that use it
        if child.kind == "assign" && child.children.len() == 2 && child.children[0].kind == "variable" && counts.get(&child.children[0].value) == Some(&1) { replacements.insert(child.children[0].value.clone(), child.children[1].clone()); } else { kept.push(child); }
    }
    // Return the rebuilt tree - Purpose: Hand it to the caller
    SyntaxNode { kind: tree.kind, value: tree.value, children: kept }
}
