// Define the common syntax tree node - Purpose: Give every parser one shared shape so later stages never know the input language
#[derive(Clone, Debug, PartialEq, Eq)]
// Define the structure called SyntaxNode - Purpose: Hold a kind, a text value, and ordered children
pub struct SyntaxNode {
    // Field holding the kind - Purpose: Say what sort of piece this node is, such as binary or variable
    pub kind: String,
    // Field holding the value - Purpose: Carry the operator name, constant text, or identifier
    pub value: String,
    // Field holding the children - Purpose: Keep the nested pieces in reading order
    pub children: Vec<SyntaxNode>,
}

// Define a function called syntax_tree_node with a kind, a value and children - Purpose: Build one node in one place
pub fn syntax_tree_node(kind: &str, value: &str, children: Vec<SyntaxNode>) -> SyntaxNode {
    // Return the new node - Purpose: Hand the caller a ready node
    SyntaxNode { kind: kind.to_string(), value: value.to_string(), children }
}

// Define a function called syntax_tree_leaf with a kind and a value - Purpose: Build a node with no children
pub fn syntax_tree_leaf(kind: &str, value: &str) -> SyntaxNode {
    // Return a node with an empty child list - Purpose: Keep leaf creation to one short call
    syntax_tree_node(kind, value, Vec::new())
}

// Define a function called syntax_tree_canonical_text with a node - Purpose: Give a node a stable text used for sorting and hashing
pub fn syntax_tree_canonical_text(node: &SyntaxNode) -> String {
    // Create a text variable called text starting with the kind and value - Purpose: Begin the textual form of this node
    let mut text = format!("{}[{}](", node.kind, node.value);
    // Loop block: for each child, append its text - Purpose: Include the whole subtree in the text
    for child in &node.children {
        // Append the child text and a comma - Purpose: Separate siblings unambiguously
        text.push_str(&syntax_tree_canonical_text(child));
        // Append the separator - Purpose: Keep sibling boundaries clear
        text.push(',');
    }
    // Close the parenthesis - Purpose: Finish the textual form
    text.push(')');
    // Return the text - Purpose: Give the caller the canonical form
    text
}

// Define a function called syntax_tree_node_count with a node - Purpose: Count nodes so hostile input can be limited
pub fn syntax_tree_node_count(node: &SyntaxNode) -> usize {
    // Return one plus the counts of all children - Purpose: Count this node and everything below it
    1 + node.children.iter().map(syntax_tree_node_count).sum::<usize>()
}

// Define a function called syntax_tree_depth with a node - Purpose: Measure nesting so hostile input can be limited
pub fn syntax_tree_depth(node: &SyntaxNode) -> usize {
    // Return one plus the deepest child depth - Purpose: Measure the longest path from here to a leaf
    1 + node.children.iter().map(syntax_tree_depth).max().unwrap_or(0)
}

// Define a function called syntax_tree_preorder with a node and a list - Purpose: Visit nodes in a fixed reading order
pub fn syntax_tree_preorder<'a>(node: &'a SyntaxNode, visited: &mut Vec<&'a SyntaxNode>) {
    // Add this node first - Purpose: Make the order parent before children
    visited.push(node);
    // Loop block: for each child in order, visit it - Purpose: Walk the whole tree left to right
    for child in &node.children {
        // Visit the child - Purpose: Recurse into the subtree
        syntax_tree_preorder(child, visited);
    }
}

// Define a function called syntax_tree_find_all with a node and a kind - Purpose: Collect every node of one kind in reading order
pub fn syntax_tree_find_all<'a>(node: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    // Create a list of all nodes in reading order - Purpose: Reuse the one fixed walk
    let mut visited = Vec::new();
    // Fill the list - Purpose: Gather the nodes
    syntax_tree_preorder(node, &mut visited);
    // Return only the nodes of the wanted kind - Purpose: Give the caller what it asked for
    visited.into_iter().filter(|candidate| candidate.kind == kind).collect()
}
