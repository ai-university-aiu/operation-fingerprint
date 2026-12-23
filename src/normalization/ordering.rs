// Import the tree helpers - Purpose: Sort by canonical text
use crate::syntax_tree::{syntax_tree_canonical_text, SyntaxNode};

// Define a function called normalization_is_commutative with a node - Purpose: Decide whether operand order is irrelevant for this node
fn normalization_is_commutative(node: &SyntaxNode) -> bool {
    // Return true for the operations named in the Specification - Purpose: addition, multiplication, and, or, equality, minimum, maximum
    match node.kind.as_str() {
        // Arm for binary nodes - Purpose: Addition, multiplication, logical and, logical or
        "binary" => matches!(node.value.as_str(), "add" | "multiply" | "and" | "or"),
        // Arm for comparisons - Purpose: Equality only
        "compare" => node.value == "equal",
        // Arm for builtin minimum and maximum - Purpose: Order of arguments never changes the answer
        "builtin_call" => matches!(node.value.as_str(), "min" | "max"),
        // Arm for library minimum and maximum - Purpose: Same rule for numpy
        "library_call" => matches!(node.value.as_str(), "numpy.minimum" | "numpy.maximum"),
        // Arm for everything else - Purpose: Order matters
        _ => false,
    }
}

// Define a function called normalization_flatten with a node - Purpose: Merge nested nodes of the same associative operation
fn normalization_flatten(node: &mut SyntaxNode) {
    // Conditional block: only add, multiply, and, or are associative here - Purpose: Make a plus b plus c equal a plus the sum of b and c
    if node.kind == "binary" && matches!(node.value.as_str(), "add" | "multiply" | "and" | "or") {
        // Create the new child list - Purpose: Collect flattened operands
        let mut flattened = Vec::new();
        // Loop block: for each child, splice same-operation children - Purpose: Remove one level of nesting
        for child in std::mem::take(&mut node.children) {
            // Conditional block: if the child is the same operation, then take its children - Purpose: Flatten
            if child.kind == node.kind && child.value == node.value { flattened.extend(child.children); } else { flattened.push(child); }
        }
        // Store the flattened children - Purpose: Replace the nested ones
        node.children = flattened;
    }
}

// Define a function called normalization_sort_node with a node - Purpose: Sort the operands of one commutative node
fn normalization_sort_node(node: &mut SyntaxNode) {
    // Conditional block: if the node wraps arguments, then sort the wrapped expressions and renumber - Purpose: Min, max and library calls keep argument wrappers
    if node.kind == "builtin_call" || node.kind == "library_call" {
        // Extract the wrapped expressions - Purpose: Sort what is inside the wrappers
        let mut expressions: Vec<SyntaxNode> = node.children.iter().filter(|child| child.kind == "argument").filter_map(|child| child.children.first().cloned()).collect();
        // Sort by canonical text - Purpose: Fix the order
        expressions.sort_by_key(syntax_tree_canonical_text);
        // Keep the non-argument children - Purpose: Keywords stay in place
        let mut rebuilt: Vec<SyntaxNode> = expressions.into_iter().enumerate().map(|(index, expression)| SyntaxNode { kind: "argument".to_string(), value: index.to_string(), children: vec![expression] }).collect();
        // Append the keywords - Purpose: Keep them
        rebuilt.extend(node.children.iter().filter(|child| child.kind != "argument").cloned());
        // Store the result - Purpose: Replace the children
        node.children = rebuilt;
    // Conditional block: otherwise sort the children directly - Purpose: Binary and compare nodes hold operands directly
    } else {
        // Sort by canonical text - Purpose: Fix the order
        node.children.sort_by_key(syntax_tree_canonical_text);
    }
}

// Define a function called normalization_sort_commutative_operands with a tree - Purpose: Make reordered operands identical
pub fn normalization_sort_commutative_operands(mut tree: SyntaxNode) -> SyntaxNode {
    // Loop block: for each child, sort inside it first - Purpose: Work from the leaves up to the root
    tree.children = tree.children.into_iter().map(normalization_sort_commutative_operands).collect();
    // Flatten associative nodes - Purpose: Remove nesting differences
    normalization_flatten(&mut tree);
    // Conditional block: if the node is commutative, then sort its operands - Purpose: Apply the rule
    if normalization_is_commutative(&tree) { normalization_sort_node(&mut tree); }
    // Return the tree - Purpose: Hand it to the caller
    tree
}
