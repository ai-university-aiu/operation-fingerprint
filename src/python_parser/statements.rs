// Import the Python syntax types - Purpose: Read the statements the parser built
use rustpython_parser::ast::{self, Expr, Ranged, Stmt};
// Import expression helpers - Purpose: Convert the expressions inside statements
use super::expressions::{python_parser_convert_expression, python_parser_operator_word, python_parser_unsupported};
// Import the context - Purpose: Share imports and constants
use super::{python_parser_range_lines, PythonContext};
// Import the candidate type - Purpose: Build the module-level candidate
use crate::operation_candidate::OperationCandidate;
// Import the tree builders - Purpose: Build the common syntax tree
use crate::syntax_tree::{syntax_tree_leaf, syntax_tree_node, SyntaxNode};

// Define a function called python_parser_register_import with a statement and a context - Purpose: Remember what each imported name stands for
pub fn python_parser_register_import(statement: &Stmt, context: &mut PythonContext) {
    // Conditional block: choose by import form - Purpose: Handle plain and from imports
    match statement {
        // Arm for plain imports - Purpose: import numpy as np maps np to numpy
        Stmt::Import(import) => {
            // Loop block: for each imported module, register it - Purpose: Several may share one statement
            for alias in &import.names {
                // Compute the key - Purpose: The alias, or the first part of the dotted name
                let key = alias.asname.as_ref().map(|name| name.as_str().to_string()).unwrap_or_else(|| alias.name.as_str().split('.').next().unwrap_or("").to_string());
                // Compute the value - Purpose: The full path when aliased, or the first part when not
                let value = if alias.asname.is_some() { alias.name.as_str().to_string() } else { key.clone() };
                // Register - Purpose: Resolve later
                context.imports.insert(key, value);
            }
        }
        // Arm for from imports - Purpose: from a.b import c as d maps d to a.b.c
        Stmt::ImportFrom(import) => {
            // Compute the module prefix - Purpose: Relative imports keep an empty prefix
            let module = import.module.as_ref().map(|name| name.as_str().to_string()).unwrap_or_default();
            // Loop block: for each imported name, register it - Purpose: Several may share one statement
            for alias in &import.names {
                // Skip star imports - Purpose: They cannot be resolved statically
                if alias.name.as_str() == "*" { continue; }
                // Compute the key - Purpose: The alias or the plain name
                let key = alias.asname.as_ref().map(|name| name.as_str().to_string()).unwrap_or_else(|| alias.name.as_str().to_string());
                // Compute the path - Purpose: Module and name joined
                let path = if module.is_empty() { alias.name.as_str().to_string() } else { format!("{}.{}", module, alias.name.as_str()) };
                // Register - Purpose: Resolve later
                context.imports.insert(key, path);
            }
        }
        // Arm for everything else - Purpose: Not an import
        _ => {}
    }
}

// Define a function called python_parser_collect_module_facts with the module and a context - Purpose: Gather imports and constants before converting functions
pub fn python_parser_collect_module_facts(suite: &[Stmt], context: &mut PythonContext) {
    // Loop block: for each top-level statement, look for facts - Purpose: Facts are only collected at module level
    for statement in suite {
        // Register imports - Purpose: Names resolve to library paths
        python_parser_register_import(statement, context);
        // Conditional block: if this is NAME = literal, then remember it - Purpose: Named constants equal their literal values
        if let Stmt::Assign(assign) = statement {
            // Conditional block: single name target with literal value - Purpose: Only simple constants are substituted
            if let (1, Some(Expr::Name(name)), Expr::Constant(_)) = (assign.targets.len(), assign.targets.first(), assign.value.as_ref()) {
                // Convert the literal - Purpose: Store it as a node
                let value = python_parser_convert_expression(&assign.value, context);
                // Remember it - Purpose: Substitute later
                context.constants.insert(name.id.as_str().to_string(), value);
            }
        }
    }
}

// Define a function called python_parser_convert_parameters with arguments and a context - Purpose: Convert a signature into parameter nodes
pub fn python_parser_convert_parameters(arguments: &ast::Arguments, context: &mut PythonContext) -> Vec<SyntaxNode> {
    // Create the list - Purpose: Collect parameter nodes in signature order
    let mut parameters = Vec::new();
    // Loop block: for each plain parameter with a possible default, convert it - Purpose: Positional-only, ordinary and keyword-only parameters
    for item in arguments.posonlyargs.iter().chain(&arguments.args).chain(&arguments.kwonlyargs) {
        // Remember the local name - Purpose: Parameters shadow imports and constants
        context.locals.insert(item.def.arg.as_str().to_string());
        // Convert the default value - Purpose: Defaults are part of the meaning
        let defaults = item.default.iter().map(|default| python_parser_convert_expression(default, context)).collect();
        // Add the parameter - Purpose: Renamed by position later
        parameters.push(syntax_tree_node("parameter", item.def.arg.as_str(), defaults));
    }
    // Loop block: for star and double-star parameters, add them - Purpose: Variable arguments
    for (kind, item) in [("star_parameter", &arguments.vararg), ("double_star_parameter", &arguments.kwarg)] {
        // Conditional block: if present, then add - Purpose: Only when declared
        if let Some(parameter) = item {
            // Remember the local name - Purpose: Shadowing
            context.locals.insert(parameter.arg.as_str().to_string());
            // Add the parameter - Purpose: Renamed later
            parameters.push(syntax_tree_leaf(kind, parameter.arg.as_str()));
        }
    }
    // Return the list - Purpose: Hand it to the caller
    parameters
}

// Define a function called python_parser_is_docstring with a statement - Purpose: Recognize a bare string statement
fn python_parser_is_docstring(statement: &Stmt) -> bool {
    // Return true for a string expression statement - Purpose: Docstrings are documentation, not operations
    matches!(statement, Stmt::Expr(expression) if matches!(expression.value.as_ref(), Expr::Constant(constant) if matches!(constant.value, ast::Constant::Str(_))))
}

// Define a function called python_parser_convert_block with statements and a context - Purpose: Convert a list of statements
pub fn python_parser_convert_block(body: &[Stmt], context: &mut PythonContext) -> Vec<SyntaxNode> {
    // Return the converted statements without the skipped ones - Purpose: Imports, docstrings and pass carry no operation
    body.iter().filter_map(|statement| python_parser_convert_statement(statement, context)).collect()
}

// Define a function called python_parser_block_node with statements and a context - Purpose: Wrap a statement list as one block node
fn python_parser_block_node(body: &[Stmt], context: &mut PythonContext) -> SyntaxNode {
    // Return the block - Purpose: Keep nested bodies grouped
    syntax_tree_node("block", "", python_parser_convert_block(body, context))
}

// Define a function called python_parser_convert_statement with a statement and a context - Purpose: Convert one statement into the common tree
pub fn python_parser_convert_statement(statement: &Stmt, context: &mut PythonContext) -> Option<SyntaxNode> {
    // Conditional block: if the statement is a docstring, then skip it - Purpose: Documentation never changes meaning
    if python_parser_is_docstring(statement) { return None; }
    // Convert an expression in one short form - Purpose: Reduce repetition below
    let mut expr = |expression: &Expr| python_parser_convert_expression(expression, context);
    // Conditional block: choose by statement kind - Purpose: One case per supported kind
    let node = match statement {
        // Arm for return - Purpose: Keep the returned value
        Stmt::Return(value) => syntax_tree_node("return", "", value.value.iter().map(|inner| expr(inner)).collect()),
        // Arm for assignment - Purpose: Targets then value
        Stmt::Assign(assign) => { let value = expr(&assign.value); let mut parts: Vec<SyntaxNode> = assign.targets.iter().map(|target| expr(target)).collect(); parts.push(value); syntax_tree_node("assign", "", parts) }
        // Arm for augmented assignment - Purpose: Target, operator word, value
        Stmt::AugAssign(assign) => { let value = expr(&assign.value); syntax_tree_node("augmented_assign", python_parser_operator_word(&assign.op), vec![expr(&assign.target), value]) }
        // Arm for annotated assignment - Purpose: Drop the annotation, keep target and value
        Stmt::AnnAssign(assign) => { let value = assign.value.iter().map(|inner| expr(inner)).collect::<Vec<_>>(); let mut parts = vec![expr(&assign.target)]; parts.extend(value); syntax_tree_node("assign", "", parts) }
        // Arm for expression statements - Purpose: Calls made for effect
        Stmt::Expr(value) => syntax_tree_node("expression_statement", "", vec![expr(&value.value)]),
        // Arm for pass - Purpose: Carries no meaning
        Stmt::Pass(_) => return None,
        // Arm for break and continue - Purpose: Loop control
        Stmt::Break(_) => syntax_tree_leaf("break", ""),
        // Arm for continue - Purpose: Loop control
        Stmt::Continue(_) => syntax_tree_leaf("continue", ""),
        // Arm for imports inside functions - Purpose: Register and skip
        Stmt::Import(_) | Stmt::ImportFrom(_) => { python_parser_register_import(statement, context); return None; }
        // Arm for everything with nested blocks - Purpose: Handled by a second function to keep this one short
        other => return Some(python_parser_convert_compound(other, context)),
    };
    // Return the node - Purpose: Hand it to the caller
    Some(node)
}

// Define a function called python_parser_convert_compound with a statement and a context - Purpose: Convert statements that hold nested blocks
fn python_parser_convert_compound(statement: &Stmt, context: &mut PythonContext) -> SyntaxNode {
    // Conditional block: choose by statement kind - Purpose: One case per supported kind
    match statement {
        // Arm for if - Purpose: Test, body, else body
        Stmt::If(branch) => { let test = python_parser_convert_expression(&branch.test, context); syntax_tree_node("if", "", vec![test, python_parser_block_node(&branch.body, context), python_parser_block_node(&branch.orelse, context)]) }
        // Arm for for loops - Purpose: Target, iterable, body, else body
        Stmt::For(looping) => { let target = python_parser_convert_expression(&looping.target, context); let iterable = python_parser_convert_expression(&looping.iter, context); syntax_tree_node("for", "", vec![target, iterable, python_parser_block_node(&looping.body, context), python_parser_block_node(&looping.orelse, context)]) }
        // Arm for while loops - Purpose: Test, body, else body
        Stmt::While(looping) => { let test = python_parser_convert_expression(&looping.test, context); syntax_tree_node("while", "", vec![test, python_parser_block_node(&looping.body, context), python_parser_block_node(&looping.orelse, context)]) }
        // Arm for nested functions - Purpose: Parameters and body inside the outer tree
        Stmt::FunctionDef(function) => { let mut parts = python_parser_convert_parameters(&function.args, context); parts.extend(python_parser_convert_block(&function.body, context)); syntax_tree_node("function", "", parts) }
        // Arm for raise - Purpose: The exception
        Stmt::Raise(raise) => syntax_tree_node("raise", "", raise.exc.iter().map(|inner| python_parser_convert_expression(inner, context)).collect()),
        // Arm for assert - Purpose: The test
        Stmt::Assert(check) => syntax_tree_node("assert", "", vec![python_parser_convert_expression(&check.test, context)]),
        // Arm for with - Purpose: Context expressions then body
        Stmt::With(with) => { let mut parts: Vec<SyntaxNode> = with.items.iter().map(|item| python_parser_convert_expression(&item.context_expr, context)).collect(); parts.push(python_parser_block_node(&with.body, context)); syntax_tree_node("with", "", parts) }
        // Arm for try - Purpose: Body, handler bodies, else, finally
        Stmt::Try(attempt) => { let mut parts = vec![python_parser_block_node(&attempt.body, context)]; for handler in &attempt.handlers { let ast::ExceptHandler::ExceptHandler(inner) = handler; parts.push(python_parser_block_node(&inner.body, context)); } parts.push(python_parser_block_node(&attempt.orelse, context)); parts.push(python_parser_block_node(&attempt.finalbody, context)); syntax_tree_node("try", "", parts) }
        // Arm for everything else - Purpose: Report instead of guessing
        other => python_parser_unsupported(context, &format!("{:?}", other).split(['(', ' ']).next().unwrap_or("statement").to_string(), u32::from(other.range().start()) as usize),
    }
}

// Define a function called python_parser_loose_candidate with loose statements and a context - Purpose: Make one candidate from module-level code
pub fn python_parser_loose_candidate(loose: &[&Stmt], context: &mut PythonContext) -> Option<OperationCandidate> {
    // Reset locals and problems - Purpose: Keep this candidate independent
    context.locals.clear();
    // Clear problems - Purpose: Report only this candidate's problems
    context.problems.clear();
    // Convert the statements that are not simple constants - Purpose: Constants were already collected as facts
    let nodes: Vec<SyntaxNode> = loose.iter().filter(|statement| !matches!(statement, Stmt::Assign(assign) if matches!(assign.value.as_ref(), Expr::Constant(_)))).filter_map(|statement| python_parser_convert_statement(statement, context)).collect();
    // Conditional block: if nothing remains, then there is no candidate - Purpose: Files with only imports and constants hold no operation
    if nodes.is_empty() { return None; }
    // Compute the lines - Purpose: From the first to the last loose statement
    let (start_line, _) = python_parser_range_lines(context, loose.first()?.range());
    // Compute the end line - Purpose: Last loose statement
    let (_, end_line) = python_parser_range_lines(context, loose.last()?.range());
    // Return the candidate - Purpose: Hand it to the caller
    Some(OperationCandidate { start_line, end_line, tree: syntax_tree_node("operation", "", nodes), problems: std::mem::take(&mut context.problems) })
}
