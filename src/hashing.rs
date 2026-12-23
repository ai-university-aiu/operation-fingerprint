// Import the SHA-256 implementation - Purpose: Use the standard hash for every fingerprint
use sha2::{Digest, Sha256};
// Import the JSON value and the canonical writer - Purpose: Hash the canonical text of descriptions
use serde_json::Value;
// Import the compact writer - Purpose: Fix the exact bytes that get hashed
use crate::canonical_json::{canonical_json_compact, canonical_json_value};
// Import the description type - Purpose: Hash descriptions directly
use crate::operation_description::OperationDescription;
// Import the tree type - Purpose: Hash trees structurally
use crate::syntax_tree::SyntaxNode;

// Define a function called hashing_sha256_hex with bytes - Purpose: Compute the SHA-256 digest as sixty-four hexadecimal digits
pub fn hashing_sha256_hex(bytes: &[u8]) -> String {
    // Create the hasher - Purpose: Prepare the standard algorithm
    let mut hasher = Sha256::new();
    // Feed the bytes - Purpose: Include the data
    hasher.update(bytes);
    // Finish and format as lowercase hexadecimal - Purpose: Produce the readable digest
    hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
}

// Define a function called hashing_compute_specification_hash with a description - Purpose: Hash the meaning of an operation
pub fn hashing_compute_specification_hash(description: &OperationDescription) -> String {
    // Convert the description to plain data - Purpose: Prepare it for canonical writing
    let mut value: Value = canonical_json_value(description);
    // Remove the recognition source - Purpose: How an operation was recognized is provenance, not meaning, so a hand-written z-score equals the library call
    if let Some(map) = value.as_object_mut() { map.remove("recognition_source"); }
    // Write the canonical compact text - Purpose: Fix the bytes that get hashed
    let canonical_text = canonical_json_compact(&value);
    // Return the prefix and the digest - Purpose: Match the sha256-colon-digits form of the Specification
    format!("sha256:{}", hashing_sha256_hex(canonical_text.as_bytes()))
}

// Define a function called hashing_tree_digest with a node - Purpose: Compute the structural digest as bare hexadecimal
fn hashing_tree_digest(node: &SyntaxNode) -> String {
    // Create the text to hash starting with kind and value - Purpose: Include what this node is
    let mut text = format!("{}\u{1f}{}\u{1f}", node.kind, node.value);
    // Loop block: for each child, append its digest - Purpose: Make the hash depend on the whole subtree
    for child in &node.children {
        // Append the child digest - Purpose: Chain the structure
        text.push_str(&hashing_tree_digest(child));
    }
    // Return the digest of the text - Purpose: Finish this node
    hashing_sha256_hex(text.as_bytes())
}

// Define a function called hashing_compute_syntax_tree_hash with a normalized tree - Purpose: Hash the shape of the normalized code
pub fn hashing_compute_syntax_tree_hash(tree: &SyntaxNode) -> String {
    // Return the prefixed digest - Purpose: Use the same textual form as the specification hash
    format!("sha256:{}", hashing_tree_digest(tree))
}

// Define a function called hashing_compute_fingerprint_identifier with the two hashes - Purpose: Name an operation by its two hashes
pub fn hashing_compute_fingerprint_identifier(specification_hash: &str, syntax_tree_hash: &str) -> String {
    // Join the hashes and hash the result - Purpose: Follow the Specification definition of the identifier
    format!("sha256:{}", hashing_sha256_hex(format!("{specification_hash}{syntax_tree_hash}").as_bytes()))
}
