// Declare the shared helpers - Purpose: Reuse the fixed settings and the in-memory pipeline
mod common;
// Import the helpers - Purpose: Shorter test bodies
use common::{common_fingerprint, common_hash, common_settings};
// Import the property testing tools - Purpose: Generate many inputs and search for counterexamples
use proptest::prelude::*;
// Import the difference module - Purpose: Check self comparison
use operation_fingerprint::difference::{difference_compare_sides, difference_side_from_record};
// Import matching - Purpose: Check symmetry
use operation_fingerprint::matching::matching_classify_pair;
// Import normalization - Purpose: Check idempotence
use operation_fingerprint::normalization::normalization_normalize_tree;
// Import the Python parser - Purpose: Get raw trees for idempotence
use operation_fingerprint::python_parser::python_parser_parse;

// Name the Python words that cannot be variable names - Purpose: Generated names must be legal
const RESERVED: [&str; 35] = ["and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield", "None", "True", "False"];

// Define a function called legal_name - Purpose: Generate a legal Python variable name that is not a library or builtin
fn legal_name() -> impl Strategy<Value = String> {
    // Build names from a letter and a few more characters - Purpose: Varied spellings
    "[a-z][a-z0-9_]{0,7}".prop_filter("legal name", |name| !RESERVED.contains(&name.as_str()) && !["len", "sum", "min", "max", "abs", "int", "set", "map", "str", "list", "dict", "bool", "zip", "any", "pow", "range", "round", "float", "tuple", "sorted", "filter", "enumerate", "eval", "exec", "compile", "getattr", "setattr", "globals", "locals", "vars", "np", "numpy"].contains(&name.as_str()))
}

// Define the property tests - Purpose: Check the rules of the Refinement document over generated inputs
proptest! {
    // Configure the number of cases - Purpose: Enough variety, quick to run
    #![proptest_config(ProptestConfig::with_cases(64))]

    // Mark as a property - Purpose: Renaming any variable never changes a hash
    #[test]
    // Define the property - Purpose: Two functions that differ only in variable names agree
    fn property_renaming_never_changes_a_hash(first in legal_name(), second in legal_name(), third in legal_name(), fourth in legal_name()) {
        // Require distinct names inside each function - Purpose: Same-name collisions would change the meaning
        prop_assume!(first != second && third != fourth);
        // Build the two functions - Purpose: Same meaning, different names
        let (left, right) = (format!("def f({first}, {second}):\n    total = {first} * {second} + 2\n    return total - {first}\n"), format!("def g({third}, {fourth}):\n    result = {third} * {fourth} + 2\n    return result - {third}\n"));
        // Compare the hashes - Purpose: Equal
        prop_assert_eq!(common_hash(&left), common_hash(&right));
    }

    // Mark as a property - Purpose: Permuting operands of commutative operations never changes a hash
    #[test]
    // Define the property - Purpose: Any ordering of an addition's operands agrees
    fn property_permuting_operands_never_changes_a_hash(order in Just(vec![0usize, 1, 2, 3]).prop_shuffle(), operator in prop::sample::select(vec!["+", "*", "and", "or"])) {
        // Name the operands - Purpose: Four parameters
        let names = ["a", "b", "c", "d"];
        // Build the reference and the permuted expression - Purpose: Same operands, different order
        let reference = names.join(&format!(" {operator} "));
        // Build the permuted text - Purpose: Shuffled order
        let permuted = order.iter().map(|index| names[*index]).collect::<Vec<_>>().join(&format!(" {operator} "));
        // Wrap them in functions - Purpose: Parseable text
        let (left, right) = (format!("def f(a, b, c, d):\n    return {reference}\n"), format!("def f(a, b, c, d):\n    return {permuted}\n"));
        // Compare - Purpose: Equal
        prop_assert_eq!(common_hash(&left), common_hash(&right));
    }

    // Mark as a property - Purpose: Normalizing an already normalized tree changes nothing
    #[test]
    // Define the property - Purpose: Idempotence over several example functions
    fn property_normalization_is_idempotent(index in 0usize..4) {
        // Choose an example - Purpose: Varied shapes
        let texts = ["def f(a, b):\n    return b + a * 2\n", "import numpy as np\n\n\ndef f(x):\n    return (x - np.mean(x)) / np.std(x)\n", "def f(v):\n    out = []\n    for item in v:\n        out.append(item * 3)\n    return out\n", "def f(p, q):\n    return min(p, q) + max(q, p)\n"];
        // Parse it - Purpose: Get the raw tree
        let tree = python_parser_parse(texts[index], "a.py").candidates.remove(0).tree;
        // Normalize once and twice - Purpose: Compare
        let once = normalization_normalize_tree(tree);
        // Normalize again - Purpose: Idempotence
        let twice = normalization_normalize_tree(once.clone());
        // Compare - Purpose: Equal
        prop_assert_eq!(once, twice);
    }

    // Mark as a property - Purpose: Classification is symmetric and self comparison is identical
    #[test]
    // Define the property - Purpose: Swapping a pair gives the same class and score
    fn property_classification_is_symmetric(left in 0usize..4, right in 0usize..4) {
        // Choose example texts - Purpose: Varied shapes
        let texts = ["def f(a, b):\n    return b + a * 2\n", "import numpy as np\n\n\ndef f(x):\n    return (x - np.mean(x)) / np.std(x)\n", "def f(v):\n    return [item * 3 for item in v]\n", "def f(p, q):\n    return min(p, q) + max(q, p)\n"];
        // Fingerprint both - Purpose: Records
        let (first, second) = (common_fingerprint("a.py", texts[left]).records.remove(0), common_fingerprint("b.py", texts[right]).records.remove(0));
        // Classify both ways - Purpose: Symmetry
        prop_assert_eq!(matching_classify_pair(&first, &second, 0.85, "both"), matching_classify_pair(&second, &first, 0.85, "both"));
        // Compare the first with itself - Purpose: identical
        prop_assert_eq!(difference_compare_sides(&difference_side_from_record(&first), &difference_side_from_record(&first), &common_settings().alias_table, "minhash").verdict, "identical");
    }

    // Mark as a property - Purpose: Any input gives records or warnings and never a panic
    #[test]
    // Define the property - Purpose: Arbitrary text and bytes never crash any parser
    fn property_arbitrary_input_never_panics(text in ".{0,200}", bytes in prop::collection::vec(any::<u8>(), 0..200)) {
        // Run the Python parser on arbitrary text - Purpose: Must not panic
        let _ = common_fingerprint("a.py", &text);
        // Run the SQL parser on arbitrary text - Purpose: Must not panic
        let _ = common_fingerprint("a.sql", &text);
        // Run the graph readers on arbitrary bytes - Purpose: Must not panic
        let _ = operation_fingerprint::graph_parsers::graph_parsers_onnx_parse(&bytes, "a.onnx");
        // Run the other graph reader - Purpose: Must not panic
        let _ = operation_fingerprint::graph_parsers::graph_parsers_tensorflow_parse(&bytes, "a.pb");
    }
}
