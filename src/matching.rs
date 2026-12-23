// Import the record type - Purpose: Classify pairs of records
use crate::fingerprint_record::FingerprintRecord;
// Import the shared pair score - Purpose: Make the scan score pairs exactly as the diff command does
use crate::difference::difference_pair_score;

// Derive the usual traits for the class - Purpose: Allow comparing and copying
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// Define the enumeration called PairClass - Purpose: Name every outcome of comparing two operations
pub enum PairClass {
    // Variant for equal meaning - Purpose: Same specification hash
    ExactDuplicate,
    // Variant for equal structure but different meaning - Purpose: Same syntax tree hash
    StructuralTwin,
    // Variant for scores at or above the threshold - Purpose: Needs review
    NearDuplicate,
    // Variant for everything else - Purpose: Not related
    Distinct,
}

// Define a function called matching_class_name with a class - Purpose: Give each class its finding_kind text
pub fn matching_class_name(class: PairClass) -> &'static str {
    // Conditional block: choose by class - Purpose: Names from the Specification
    match class {
        // Arm - Purpose: exact
        PairClass::ExactDuplicate => "exact_duplicate",
        // Arm - Purpose: structural
        PairClass::StructuralTwin => "structural_twin",
        // Arm - Purpose: near
        PairClass::NearDuplicate => "near_duplicate",
        // Arm - Purpose: unrelated
        PairClass::Distinct => "distinct",
    }
}

// Define a function called matching_classify_pair with two records, a threshold and a method - Purpose: Decide how two operations relate
pub fn matching_classify_pair(left: &FingerprintRecord, right: &FingerprintRecord, threshold: f64, method: &str) -> (PairClass, f64) {
    // Conditional block: equal specification hashes are exact duplicates with score one - Purpose: Same meaning
    if left.specification_hash == right.specification_hash { return (PairClass::ExactDuplicate, 1.0); }
    // Compute the similarity score - Purpose: Needed for the other classes
    let score = difference_pair_score(&left.operation_description, &right.operation_description, Some((&left.similarity_vector, &right.similarity_vector)), method);
    // Conditional block: equal syntax tree hashes are structural twins - Purpose: Same shape, different meaning
    if left.syntax_tree_hash == right.syntax_tree_hash { return (PairClass::StructuralTwin, score); }
    // Conditional block: scores at or above the threshold are near duplicates - Purpose: Needs a person to review
    if score >= threshold { return (PairClass::NearDuplicate, score); }
    // Return distinct - Purpose: Not related enough
    (PairClass::Distinct, score)
}

// Define a function called matching_find_root with a parent list and an index - Purpose: Find the cluster leader in a union-find structure
fn matching_find_root(parents: &mut Vec<usize>, index: usize) -> usize {
    // Conditional block: if the index is not its own parent, then follow and compress - Purpose: Keep lookups fast
    if parents[index] != index { let root = matching_find_root(parents, parents[index]); parents[index] = root; }
    // Return the leader - Purpose: Identify the cluster
    parents[index]
}

// Define a function called matching_build_clusters with a record count and linked pairs - Purpose: Group linked records into clusters
pub fn matching_build_clusters(count: usize, links: &[(usize, usize)]) -> Vec<Vec<usize>> {
    // Create the parent list - Purpose: Every record starts alone
    let mut parents: Vec<usize> = (0..count).collect();
    // Loop block: for each link, merge the two clusters - Purpose: Transitive grouping
    for (left, right) in links {
        // Find both leaders - Purpose: Know the current clusters
        let (first, second) = (matching_find_root(&mut parents, *left), matching_find_root(&mut parents, *right));
        // Merge toward the smaller index - Purpose: Deterministic leaders
        if first != second { parents[first.max(second)] = first.min(second); }
    }
    // Create the cluster map - Purpose: Collect members by leader
    let mut clusters: std::collections::BTreeMap<usize, Vec<usize>> = std::collections::BTreeMap::new();
    // Loop block: for each record in a link, add it to its cluster - Purpose: Only linked records form clusters
    for index in links.iter().flat_map(|(left, right)| [*left, *right]) { let root = matching_find_root(&mut parents, index); clusters.entry(root).or_default().push(index); }
    // Sort and deduplicate members - Purpose: Stable output
    clusters.into_values().map(|mut members| { members.sort(); members.dedup(); members }).collect()
}
