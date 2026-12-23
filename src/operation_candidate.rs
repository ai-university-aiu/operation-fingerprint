// Import the tree type - Purpose: Carry each candidate's syntax tree
use crate::syntax_tree::SyntaxNode;
// Import the warning type - Purpose: Carry file-level warnings out of the parsers
use crate::fingerprint_record::WarningRecord;

// Derive the usual traits for a problem - Purpose: Allow copying and debugging
#[derive(Clone, Debug, PartialEq, Eq)]
// Define the structure called CandidateProblem - Purpose: Record a reason a candidate cannot be fingerprinted
pub struct CandidateProblem {
    // Field holding the warning code - Purpose: Say whether it is dynamic reflection or unparseable code
    pub warning_code: String,
    // Field holding the message - Purpose: Explain in plain words
    pub message: String,
    // Field holding the line - Purpose: Point at the cause
    pub line: usize,
}

// Derive the usual traits for a candidate - Purpose: Allow copying and debugging
#[derive(Clone, Debug)]
// Define the structure called OperationCandidate - Purpose: Be what a parser hands to the fingerprinting pipeline
pub struct OperationCandidate {
    // Field holding the first line - Purpose: Say where the operation starts
    pub start_line: usize,
    // Field holding the last line - Purpose: Say where the operation ends
    pub end_line: usize,
    // Field holding the syntax tree - Purpose: The shape to be normalized and hashed
    pub tree: SyntaxNode,
    // Field holding the problems - Purpose: A candidate with problems is reported and never fingerprinted silently
    pub problems: Vec<CandidateProblem>,
}

// Derive the usual traits for a parsed file - Purpose: Allow debugging
#[derive(Clone, Debug, Default)]
// Define the structure called ParsedFile - Purpose: Be the full answer of one parser for one file
pub struct ParsedFile {
    // Field holding the candidates - Purpose: The operations found
    pub candidates: Vec<OperationCandidate>,
    // Field holding the warnings - Purpose: File-level warnings such as unreadable files
    pub warnings: Vec<WarningRecord>,
}
