// Import the record types - Purpose: Read and build similarity vectors
use crate::fingerprint_record::{FingerprintRecord, SimilarityVector};
// Import the tree helpers - Purpose: Walk the normalized tree in a fixed order
use crate::syntax_tree::{syntax_tree_preorder, SyntaxNode};
// Import the map type - Purpose: Group records into buckets
use std::collections::{BTreeMap, BTreeSet};

// Name the version of the similarity rules - Purpose: Stop comparisons between sketches made by different rules
pub const SIMILARITY_VERSION: &str = "1";
// Name the count of MinHash positions - Purpose: One hundred twenty-eight as the Specification requires
pub const MINHASH_LENGTH: usize = 128;
// Name the shingle size - Purpose: Windows of three consecutive node labels, chosen by measurement in the Refinement document
pub const SHINGLE_SIZE: usize = 3;
// Name the fixed base seed - Purpose: Every machine derives the same one hundred twenty-eight seeds
const SEED_BASE: u64 = 0x9E37_79B9_7F4A_7C15;
// Name the count of bands - Purpose: Thirty-two bands of four values each
const BAND_COUNT: usize = 32;
// Name the largest record count compared all-pairs - Purpose: Small repositories get exact candidate search, larger ones use bands
const ALL_PAIRS_LIMIT: usize = 2000;

// Define a function called similarity_mix with a number - Purpose: Spread bits so every output bit depends on every input bit
pub fn similarity_mix(value: u64) -> u64 {
    // Add the golden constant - Purpose: Start the SplitMix64 finalizer
    let mut mixed = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    // First xor-multiply step - Purpose: Spread high bits down
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    // Second xor-multiply step - Purpose: Spread again
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    // Return the final xor - Purpose: Finish the mix
    mixed ^ (mixed >> 31)
}

// Define a function called similarity_text_hash with a text - Purpose: Hash text to sixty-four bits identically on every platform
fn similarity_text_hash(text: &str) -> u64 {
    // Start from the FNV offset basis - Purpose: Fixed starting state
    let mut state: u64 = 0xcbf2_9ce4_8422_2325;
    // Loop block: for each byte, fold it in - Purpose: Standard FNV-1a
    for byte in text.bytes() { state = (state ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3); }
    // Return the mixed result - Purpose: Improve the bit spread
    similarity_mix(state)
}

// Define a function called similarity_label with a node - Purpose: Name a node for shingling, ignoring spelling that normalization left in
fn similarity_label(node: &SyntaxNode) -> String {
    // Conditional block: choose by kind - Purpose: Values of constants and variables must not split near duplicates
    match node.kind.as_str() {
        // Arm for kinds whose value is spelling - Purpose: Use the kind alone
        "number" | "string" | "boolean" | "none" | "variable" | "parameter" | "star_parameter" | "double_star_parameter" | "argument" => node.kind.clone(),
        // Arm for everything else - Purpose: Kind and value together
        _ => format!("{}:{}", node.kind, node.value),
    }
}

// Define a function called similarity_shingles with a tree - Purpose: List every window of consecutive node labels
pub fn similarity_shingles(tree: &SyntaxNode) -> Vec<String> {
    // Walk the tree - Purpose: Fixed reading order
    let mut visited = Vec::new();
    // Fill the list - Purpose: Gather nodes
    syntax_tree_preorder(tree, &mut visited);
    // Convert to labels - Purpose: Shingle on labels
    let labels: Vec<String> = visited.into_iter().map(similarity_label).collect();
    // Conditional block: if the tree is shorter than one window, then use a single shingle - Purpose: Tiny trees still get a vector
    if labels.len() < SHINGLE_SIZE { return vec![labels.join("|")]; }
    // Return each window joined - Purpose: The shingle set
    labels.windows(SHINGLE_SIZE).map(|window| window.join("|")).collect()
}

// Define a function called similarity_seed with a position - Purpose: Derive the fixed seed of one MinHash position
fn similarity_seed(position: usize) -> u64 {
    // Return the mixed seed - Purpose: Deterministic on every machine
    similarity_mix(SEED_BASE.wrapping_add((position as u64).wrapping_mul(0xD1B5_4A32_D192_ED03)))
}

// Define a function called similarity_compute_vector with a normalized tree - Purpose: Build the MinHash and SimHash sketches
pub fn similarity_compute_vector(tree: &SyntaxNode) -> SimilarityVector {
    // Hash every distinct shingle - Purpose: MinHash works on a set, so duplicates are removed
    let hashes: BTreeSet<u64> = similarity_shingles(tree).iter().map(|shingle| similarity_text_hash(shingle)).collect();
    // Build the MinHash signature - Purpose: One minimum per seed
    let minhash_signature: Vec<u32> = (0..MINHASH_LENGTH).map(|position| { let seed = similarity_seed(position); (hashes.iter().map(|hash| similarity_mix(hash ^ seed)).min().unwrap_or(0) >> 32) as u32 }).collect();
    // Create the bit vote counters - Purpose: One counter per SimHash bit
    let mut votes = [0i64; 64];
    // Loop block: for each shingle hash and bit, vote - Purpose: Majority vote of the shingle bits
    for hash in &hashes { for (bit, vote) in votes.iter_mut().enumerate() { *vote += if (hash >> bit) & 1 == 1 { 1 } else { -1 }; } }
    // Build the SimHash value - Purpose: A bit is one when more shingles vote one than zero
    let simhash: u64 = votes.iter().enumerate().fold(0u64, |accumulated, (bit, vote)| if *vote > 0 { accumulated | (1u64 << bit) } else { accumulated });
    // Return the vector - Purpose: Hand it to the caller
    SimilarityVector { similarity_version: SIMILARITY_VERSION.to_string(), minhash_signature, simhash_value: format!("{simhash:016x}") }
}

// Define a function called similarity_round with a score - Purpose: Round scores to four decimals so output text is stable
pub fn similarity_round(score: f64) -> f64 {
    // Return the rounded value - Purpose: Fixed precision
    (score * 10000.0).round() / 10000.0
}

// Define a function called similarity_compare_vectors with two vectors and a method - Purpose: Score how alike two operations are
pub fn similarity_compare_vectors(left: &SimilarityVector, right: &SimilarityVector, method: &str) -> f64 {
    // Count agreeing MinHash positions - Purpose: Estimates the overlap of shingle sets
    let agreeing = left.minhash_signature.iter().zip(&right.minhash_signature).filter(|(first, second)| first == second).count();
    // Compute the MinHash score - Purpose: Agreement fraction
    let minhash_score = agreeing as f64 / MINHASH_LENGTH as f64;
    // Parse both SimHash values - Purpose: Compare as numbers
    let (first, second) = (u64::from_str_radix(&left.simhash_value, 16).unwrap_or(0), u64::from_str_radix(&right.simhash_value, 16).unwrap_or(0));
    // Compute the SimHash score - Purpose: One minus the fraction of differing bits
    let simhash_score = (64 - (first ^ second).count_ones()) as f64 / 64.0;
    // Choose the score by method - Purpose: Follow the setting
    similarity_round(match method { "minhash" => minhash_score, "simhash" => simhash_score, _ => minhash_score.max(simhash_score) })
}

// Define a function called similarity_find_candidate_pairs with the records - Purpose: List the pairs worth classifying
pub fn similarity_find_candidate_pairs(records: &[FingerprintRecord]) -> Vec<(usize, usize)> {
    // Conditional block: small inputs are compared all-pairs - Purpose: Exact and complete for the common case
    if records.len() <= ALL_PAIRS_LIMIT {
        // Return every pair - Purpose: No pair can be missed
        return (0..records.len()).flat_map(|left| (left + 1..records.len()).map(move |right| (left, right))).collect();
    }
    // Create the buckets - Purpose: Group by specification hash and by band
    let mut buckets: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    // Loop block: for each record, add it to its buckets - Purpose: Only records sharing a bucket become candidates
    for (index, record) in records.iter().enumerate() {
        // Add to the specification hash bucket - Purpose: Exact duplicates always meet
        buckets.entry(record.specification_hash.clone()).or_default().push(index);
        // Loop block: for each band, add to the band bucket - Purpose: Similar records agree on at least one band
        for band in 0..BAND_COUNT { buckets.entry(format!("band{band}:{:?}", &record.similarity_vector.minhash_signature[band * 4..band * 4 + 4])).or_default().push(index); }
    }
    // Collect distinct pairs from every bucket - Purpose: Sorted and unique for stable output
    let mut pairs = BTreeSet::new();
    // Loop block: for each bucket, add all pairs inside it - Purpose: Candidates
    for members in buckets.values() { for (position, left) in members.iter().enumerate() { for right in &members[position + 1..] { pairs.insert((*left.min(right), *left.max(right))); } } }
    // Return the pairs - Purpose: Hand them to the caller
    pairs.into_iter().collect()
}
