// Import the value text rule - Purpose: Write ddof values canonically
use super::values::normalization_value_text;
// Import the tree builders - Purpose: Build statistic nodes
use crate::syntax_tree::{syntax_tree_leaf, syntax_tree_node, SyntaxNode};

// Define a function called normalization_statistic_name with a library path - Purpose: Recognize library statistics and their default degrees of freedom
fn normalization_statistic_name(path: &str) -> Option<(&'static str, &'static str)> {
    // Conditional block: choose by library path - Purpose: Pair each with its statistic and default setting
    match path {
        // Arm for mean functions - Purpose: Average value
        "numpy.mean" | "numpy.average" | "statistics.mean" | "numpy.nanmean" => Some(("mean", "")),
        // Arm for population standard deviation - Purpose: Divides by n
        "numpy.std" | "statistics.pstdev" => Some(("std", "0")),
        // Arm for sample standard deviation - Purpose: Divides by n minus one
        "statistics.stdev" => Some(("std", "1")),
        // Arm for minimum functions - Purpose: Smallest value
        "numpy.min" | "numpy.amin" => Some(("min", "")),
        // Arm for maximum functions - Purpose: Largest value
        "numpy.max" | "numpy.amax" => Some(("max", "")),
        // Arm for everything else - Purpose: Not a statistic
        _ => None,
    }
}

// Define a function called normalization_build_statistic with a name, a default, an operand and the other arguments - Purpose: Build one canonical statistic node
fn normalization_build_statistic(name: &str, default_ddof: &str, operand: SyntaxNode, others: Vec<SyntaxNode>) -> SyntaxNode {
    // Create the children starting with the operand - Purpose: The data the statistic reads
    let mut children = vec![operand];
    // Create a flag for finding the setting - Purpose: Add the default only when no explicit setting exists
    let mut has_ddof = false;
    // Loop block: for each other argument, keep it, renaming ddof - Purpose: Same setting under one name
    for other in others {
        // Conditional block: if this is the ddof keyword, then rename it - Purpose: numpy calls it ddof
        if other.kind == "keyword" && (other.value == "ddof" || other.value == "delta_degrees_of_freedom") {
            // Mark as found - Purpose: Skip the default
            has_ddof = true;
            // Keep it under the canonical name - Purpose: One name
            children.push(syntax_tree_node("keyword", "delta_degrees_of_freedom", other.children));
        // Conditional block: otherwise keep the argument - Purpose: Axis and similar settings matter
        } else { children.push(other); }
    }
    // Conditional block: if this is a standard deviation without an explicit setting, then add the default - Purpose: Make the default visible and comparable
    if name == "std" && !has_ddof {
        // Add the default keyword - Purpose: ddof zero or unspecified
        children.push(syntax_tree_node("keyword", "delta_degrees_of_freedom", vec![syntax_tree_leaf("string", if default_ddof.is_empty() { "unspecified" } else { default_ddof })]));
        // Conditional block: numeric defaults are numbers - Purpose: Match explicit numbers
        if !default_ddof.is_empty() { if let Some(last) = children.last_mut() { last.children = vec![syntax_tree_leaf("number", default_ddof)]; } }
    }
    // Return the statistic node - Purpose: Hand it to the caller
    syntax_tree_node("statistic", name, children)
}

// Define a function called normalization_canonicalize_statistics with a tree - Purpose: Make numpy, method and SQL statistics look alike
pub fn normalization_canonicalize_statistics(mut tree: SyntaxNode) -> SyntaxNode {
    // Convert the children first - Purpose: Work from the leaves up
    tree.children = tree.children.into_iter().map(normalization_canonicalize_statistics).collect();
    // Conditional block: library function statistics - Purpose: numpy.mean(x) becomes a statistic of x
    if tree.kind == "library_call" {
        // Conditional block: if the path is a known statistic, then convert - Purpose: Apply the table
        if let Some((name, default_ddof)) = normalization_statistic_name(&tree.value) {
            // Split the first positional argument from the rest - Purpose: The operand is argument zero
            let (first, rest): (Vec<SyntaxNode>, Vec<SyntaxNode>) = tree.children.into_iter().partition(|child| child.kind == "argument" && child.value == "0");
            // Take the operand expression - Purpose: Unwrap the argument
            let operand = first.into_iter().next().and_then(|argument| argument.children.into_iter().next()).unwrap_or_else(|| syntax_tree_leaf("none", "none"));
            // Return the statistic - Purpose: Canonical form
            return normalization_build_statistic(name, default_ddof, operand, rest);
        }
    }
    // Conditional block: method statistics - Purpose: x.mean() becomes a statistic of x
    if tree.kind == "method_call" && matches!(tree.value.as_str(), "mean" | "std" | "min" | "max") && !tree.children.is_empty() {
        // Take the receiver - Purpose: The data the method reads
        let receiver = tree.children.remove(0);
        // Return the statistic - Purpose: Canonical form with an unspecified default for std
        return normalization_build_statistic(&tree.value.clone(), "", receiver, tree.children);
    }
    // Return the tree unchanged - Purpose: Nothing to convert here
    tree
}

// Define a function called normalization_statistic_setting with a statistic node and a name - Purpose: Read one setting of a statistic as text
pub fn normalization_statistic_setting(node: &SyntaxNode, setting: &str) -> Option<String> {
    // Return the text of the named keyword child, if any - Purpose: Used by the pattern recognizer
    node.children.iter().find(|child| child.kind == "keyword" && child.value == setting).and_then(|child| child.children.first()).map(normalization_value_text)
}
