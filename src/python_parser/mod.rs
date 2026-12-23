// Declare the expression converter - Purpose: Keep this file short by splitting the work
mod expressions;
// Declare the statement converter - Purpose: Keep this file short by splitting the work
mod statements;
// Import the parser trait and tree types - Purpose: Use the chosen Python parser crate
use rustpython_parser::{ast, Parse};
// Import ranges - Purpose: Convert byte offsets to line numbers
use rustpython_parser::ast::Ranged;
// Import the shared map types - Purpose: Hold imports and constants
use std::collections::{BTreeMap, BTreeSet};
// Import candidate types - Purpose: Hand results to the pipeline
use crate::operation_candidate::{CandidateProblem, OperationCandidate, ParsedFile};
// Import the warning builder - Purpose: Report files that cannot be parsed
use crate::fingerprint_record::{fingerprint_record_warning, SourceLocation};
// Import the tree builders - Purpose: Build candidate trees
use crate::syntax_tree::{syntax_tree_node, SyntaxNode};

// Derive debugging for the context - Purpose: Ease testing
#[derive(Default)]
// Define the structure called PythonContext - Purpose: Carry what the converters need to share while walking one file
pub struct PythonContext {
    // Field holding import names - Purpose: Resolve a short name such as np to its library path
    pub imports: BTreeMap<String, String>,
    // Field holding module-level constants - Purpose: Replace a named constant by its value so named and literal copies agree
    pub constants: BTreeMap<String, SyntaxNode>,
    // Field holding local names - Purpose: Stop constants from replacing shadowing locals
    pub locals: BTreeSet<String>,
    // Field holding problems found while converting - Purpose: Report dynamic reflection and unsupported constructs
    pub problems: Vec<CandidateProblem>,
    // Field holding the start offset of each line - Purpose: Convert offsets to line numbers
    pub line_starts: Vec<usize>,
}

// Define a function called python_parser_line_of with a context and an offset - Purpose: Convert a byte offset to a one-based line number
pub fn python_parser_line_of(context: &PythonContext, offset: usize) -> usize {
    // Return the count of line starts at or before the offset - Purpose: That count is the line number
    context.line_starts.partition_point(|start| *start <= offset)
}

// Define a function called python_parser_range_lines with a context and a range - Purpose: Find the first and last line of a node
pub fn python_parser_range_lines(context: &PythonContext, range: rustpython_parser::text_size::TextRange) -> (usize, usize) {
    // Compute the start line - Purpose: First line of the node
    let start = python_parser_line_of(context, u32::from(range.start()) as usize);
    // Compute the end line from the last byte - Purpose: Last line of the node
    let end = python_parser_line_of(context, (u32::from(range.end()) as usize).saturating_sub(1));
    // Return both - Purpose: Hand them to the caller
    (start, end.max(start))
}

// Define a function called python_parser_parse with the text and its location - Purpose: Turn Python source into operation candidates without running anything
pub fn python_parser_parse(text: &str, location: &str) -> ParsedFile {
    // Create the empty answer - Purpose: Fill it in as we go
    let mut parsed = ParsedFile::default();
    // Parse the text - Purpose: Use the Python parser crate, which only reads and never runs code
    let suite = match ast::Suite::parse(text, location) {
        // Arm for success - Purpose: Keep the statements
        Ok(suite) => suite,
        // Arm for failure - Purpose: Report the whole file as unparseable instead of skipping it silently
        Err(error) => {
            // Compute the line of the error - Purpose: Point at the cause
            let line = text[..(u32::from(error.offset) as usize).min(text.len())].matches('\n').count() + 1;
            // Build the warning location - Purpose: Say where
            let source_location = SourceLocation { location: location.to_string(), start_line: line, end_line: line, language: "python".to_string() };
            // Add the warning - Purpose: Never skip silently
            parsed.warnings.push(fingerprint_record_warning("unparseable_operation", "warning", &format!("the Python text could not be parsed: {}", error.error), Some(source_location)));
            // Return the answer - Purpose: Nothing more can be done for this file
            return parsed;
        }
    };
    // Create the context with its line starts computed so line lookups work - Purpose: Share imports and constants and enable line lookups
    let mut context = PythonContext { line_starts: std::iter::once(0).chain(text.match_indices('\n').map(|(index, _)| index + 1)).collect(), ..PythonContext::default() };
    // Collect imports and constants from the module level - Purpose: Resolve names inside functions
    statements::python_parser_collect_module_facts(&suite, &mut context);
    // Collect candidates - Purpose: Every function and the loose module-level code
    parsed.candidates = python_parser_collect_candidates(&suite, &mut context);
    // Return the answer - Purpose: Hand it to the pipeline
    parsed
}

// Define a function called python_parser_collect_candidates with statements and a context - Purpose: Find every function and module-level block
fn python_parser_collect_candidates(suite: &[ast::Stmt], context: &mut PythonContext) -> Vec<OperationCandidate> {
    // Create the list - Purpose: Collect candidates
    let mut candidates = Vec::new();
    // Create the loose statement list - Purpose: Gather module-level statements that are not definitions
    let mut loose: Vec<&ast::Stmt> = Vec::new();
    // Loop block: for each statement, classify it - Purpose: Functions and classes become candidates, the rest is loose code
    for statement in suite {
        // Conditional block: choose by kind - Purpose: Handle definitions, classes, and loose code
        match statement {
            // Arm for functions - Purpose: Each function is one candidate
            ast::Stmt::FunctionDef(function) => candidates.push(python_parser_function_candidate(statement, &function.name, &function.args, &function.body, context)),
            // Arm for async functions - Purpose: Treat them like functions
            ast::Stmt::AsyncFunctionDef(function) => candidates.push(python_parser_function_candidate(statement, &function.name, &function.args, &function.body, context)),
            // Arm for classes - Purpose: Their methods are candidates
            ast::Stmt::ClassDef(class) => candidates.extend(python_parser_collect_candidates(&class.body, context)),
            // Arm for imports - Purpose: Imports are facts, not operations
            ast::Stmt::Import(_) | ast::Stmt::ImportFrom(_) => {}
            // Arm for everything else - Purpose: Keep as loose module-level code
            other => loose.push(other),
        }
    }
    // Conditional block: if there is loose code worth fingerprinting, then add one candidate - Purpose: Scripts without functions are still analyzed
    if let Some(candidate) = statements::python_parser_loose_candidate(&loose, context) {
        // Add the candidate - Purpose: Include it
        candidates.push(candidate);
    }
    // Return the list - Purpose: Hand it to the caller
    candidates
}

// Define a function called python_parser_function_candidate with the pieces of a function - Purpose: Convert one function into a candidate
fn python_parser_function_candidate(statement: &ast::Stmt, _name: &ast::Identifier, arguments: &ast::Arguments, body: &[ast::Stmt], context: &mut PythonContext) -> OperationCandidate {
    // Reset local names and problems - Purpose: Keep each function independent
    context.locals.clear();
    // Clear the problems - Purpose: Report only this function's problems
    context.problems.clear();
    // Convert the parameters - Purpose: Parameters are renamed by position
    let mut children = statements::python_parser_convert_parameters(arguments, context);
    // Convert the body - Purpose: The body carries the meaning
    children.extend(statements::python_parser_convert_block(body, context));
    // Compute the line range - Purpose: Say where the function lives
    let (start_line, end_line) = python_parser_range_lines(context, statement.range());
    // Return the candidate - Purpose: Hand it to the caller
    OperationCandidate { start_line, end_line, tree: syntax_tree_node("operation", "", children), problems: std::mem::take(&mut context.problems) }
}
