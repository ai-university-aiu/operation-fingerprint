// Import the SQL syntax types - Purpose: Read the statements the SQL parser built
use sqlparser::ast::{BinaryOperator, Expr, FunctionArg, FunctionArgExpr, FunctionArguments, Query, SelectItem, SetExpr, Spanned, Statement, UnaryOperator, Value, WindowType};
// Import the dialects - Purpose: Try a generic reader first, then Spark and Databricks flavors
use sqlparser::dialect::{DatabricksDialect, Dialect, GenericDialect, SparkSqlDialect};
// Import the SQL parser - Purpose: Turn text into statements without running anything
use sqlparser::parser::Parser;
// Import the candidate types - Purpose: Hand results to the pipeline
use crate::operation_candidate::{CandidateProblem, OperationCandidate, ParsedFile};
// Import the warning builder - Purpose: Report text that cannot be parsed
use crate::fingerprint_record::{fingerprint_record_warning, SourceLocation};
// Import the tree builders - Purpose: Build the common syntax tree
use crate::syntax_tree::{syntax_tree_leaf, syntax_tree_node, SyntaxNode};

// Define a function called structured_query_parser_problem with a list, a message and a line - Purpose: Record a construct that is not supported
fn structured_query_parser_problem(problems: &mut Vec<CandidateProblem>, what: &str, line: usize) -> SyntaxNode {
    // Record the problem - Purpose: Never skip silently
    problems.push(CandidateProblem { warning_code: "unparseable_operation".to_string(), message: format!("the SQL construct {what} is not supported by the normalizer"), line });
    // Return a marker node - Purpose: Keep the tree well formed
    syntax_tree_leaf("unsupported", what)
}

// Define a function called structured_query_parser_arguments with a function's arguments and the problem list - Purpose: Convert function arguments into wrapped argument nodes
fn structured_query_parser_arguments(arguments: &FunctionArguments, problems: &mut Vec<CandidateProblem>, line: usize) -> Vec<SyntaxNode> {
    // Conditional block: only plain argument lists are supported - Purpose: Subquery arguments are reported
    let FunctionArguments::List(list) = arguments else { return Vec::new() };
    // Create the result list - Purpose: Collect wrapped arguments
    let mut wrapped = Vec::new();
    // Loop block: for each argument with its index, convert it - Purpose: Keep position information
    for (index, argument) in list.args.iter().enumerate() {
        // Take the expression of either argument form - Purpose: Named and unnamed arguments both carry one
        let expression = match argument { FunctionArg::Unnamed(FunctionArgExpr::Expr(inner)) | FunctionArg::Named { arg: FunctionArgExpr::Expr(inner), .. } => structured_query_parser_expression(inner, problems), _ => structured_query_parser_problem(problems, "wildcard argument", line) };
        // Wrap it - Purpose: Same shape as Python calls
        wrapped.push(syntax_tree_node("argument", &index.to_string(), vec![expression]));
    }
    // Return the list - Purpose: Hand it to the caller
    wrapped
}

// Define a function called structured_query_parser_function with a function and the problem list - Purpose: Convert a function call, giving statistics their canonical form
fn structured_query_parser_function(function: &sqlparser::ast::Function, problems: &mut Vec<CandidateProblem>, line: usize) -> SyntaxNode {
    // Read the lowercase name - Purpose: SQL names are case-insensitive
    let name = function.name.to_string().to_lowercase();
    // Convert the arguments - Purpose: Build argument nodes
    let arguments = structured_query_parser_arguments(&function.args, problems, line);
    // Take the first argument's expression for statistics - Purpose: The data being summarized
    let operand = arguments.first().and_then(|argument| argument.children.first().cloned());
    // Build the core node - Purpose: Statistics are canonical, everything else is a library call named sql.name
    let core = match (name.as_str(), operand) {
        // Arm for averages - Purpose: Same as numpy mean
        ("avg" | "mean", Some(operand)) if arguments.len() == 1 => syntax_tree_node("statistic", "mean", vec![operand]),
        // Arm for population deviation - Purpose: Degrees of freedom zero
        ("stddev_pop" | "stddevp", Some(operand)) if arguments.len() == 1 => syntax_tree_node("statistic", "std", vec![operand, syntax_tree_node("keyword", "delta_degrees_of_freedom", vec![syntax_tree_leaf("number", "0")])]),
        // Arm for sample deviation - Purpose: Degrees of freedom one
        ("stddev_samp" | "stddev" | "std", Some(operand)) if arguments.len() == 1 => syntax_tree_node("statistic", "std", vec![operand, syntax_tree_node("keyword", "delta_degrees_of_freedom", vec![syntax_tree_leaf("number", "1")])]),
        // Arm for minimum and maximum - Purpose: Aggregates with one argument
        ("min" | "max", Some(operand)) if arguments.len() == 1 => syntax_tree_node("statistic", &name, vec![operand]),
        // Arm for everything else - Purpose: Matched against the alias table as sql.name
        _ => syntax_tree_node("library_call", &format!("sql.{name}"), arguments),
    };
    // Conditional block: choose by the window clause - Purpose: A window with partitions changes the meaning
    match &function.over {
        // Arm for an inline window with partitions or ordering - Purpose: Keep them in the tree
        Some(WindowType::WindowSpec(spec)) if !spec.partition_by.is_empty() || !spec.order_by.is_empty() => { let mut children = vec![core]; children.extend(spec.partition_by.iter().map(|inner| structured_query_parser_expression(inner, problems))); children.extend(spec.order_by.iter().map(|inner| structured_query_parser_expression(&inner.expr, problems))); syntax_tree_node("window", "", children) }
        // Arm for named windows - Purpose: Cannot be resolved statically, so report
        Some(WindowType::NamedWindow(_)) => { structured_query_parser_problem(problems, "named window", line); core }
        // Arm for no window or an empty one - Purpose: Whole-table statistic
        _ => core,
    }
}

// Define a function called structured_query_parser_expression with an expression and the problem list - Purpose: Convert one SQL expression into the common tree
pub fn structured_query_parser_expression(expression: &Expr, problems: &mut Vec<CandidateProblem>) -> SyntaxNode {
    // Compute the line - Purpose: Point problems at the right place
    let line = expression.span().start.line as usize;
    // Conditional block: choose by expression kind - Purpose: One case per supported kind
    match expression {
        // Arm for column names - Purpose: Columns are variables
        Expr::Identifier(identifier) => syntax_tree_leaf("variable", &identifier.value.to_lowercase()),
        // Arm for qualified column names - Purpose: Only the column part matters
        Expr::CompoundIdentifier(parts) => syntax_tree_leaf("variable", &parts.last().map(|part| part.value.to_lowercase()).unwrap_or_default()),
        // Arm for parentheses - Purpose: Grouping is already in the tree
        Expr::Nested(inner) => structured_query_parser_expression(inner, problems),
        // Arm for literals - Purpose: Constants
        Expr::Value(value) => match &value.value { Value::Number(text, _) => syntax_tree_leaf("number", &text.to_string()), Value::SingleQuotedString(text) => syntax_tree_leaf("string", text), Value::Boolean(flag) => syntax_tree_leaf("boolean", if *flag { "true" } else { "false" }), Value::Null => syntax_tree_leaf("none", "none"), other => structured_query_parser_problem(problems, &format!("{other}"), line) },
        // Arm for binary operators - Purpose: Arithmetic, comparison and logic
        Expr::BinaryOp { left, op, right } => structured_query_parser_binary(left, op, right, problems, line),
        // Arm for unary operators - Purpose: Negation and not
        Expr::UnaryOp { op, expr } => { let inner = structured_query_parser_expression(expr, problems); match op { UnaryOperator::Minus if inner.kind == "number" => syntax_tree_leaf("number", &format!("-{}", inner.value)), UnaryOperator::Minus => syntax_tree_node("unary", "negate", vec![inner]), UnaryOperator::Not => syntax_tree_node("unary", "not", vec![inner]), UnaryOperator::Plus => inner, _ => structured_query_parser_problem(problems, "unary operator", line) } }
        // Arm for functions - Purpose: Statistics and library calls
        Expr::Function(function) => structured_query_parser_function(function, problems, line),
        // Arm for casts - Purpose: Keep the target type as text
        Expr::Cast { expr, data_type, .. } => syntax_tree_node("cast", &data_type.to_string().to_lowercase(), vec![structured_query_parser_expression(expr, problems)]),
        // Arm for between - Purpose: Same as two comparisons joined by and
        Expr::Between { expr, negated: false, low, high } => syntax_tree_node("binary", "and", vec![syntax_tree_node("compare", "greater_or_equal", vec![structured_query_parser_expression(expr, problems), structured_query_parser_expression(low, problems)]), syntax_tree_node("compare", "less_or_equal", vec![structured_query_parser_expression(expr, problems), structured_query_parser_expression(high, problems)])]),
        // Arm for case expressions - Purpose: Conditions, results and the else result
        Expr::Case { operand, conditions, else_result, .. } => { let mut parts: Vec<SyntaxNode> = operand.iter().map(|inner| structured_query_parser_expression(inner, problems)).collect(); for branch in conditions { parts.push(syntax_tree_node("when", "", vec![structured_query_parser_expression(&branch.condition, problems), structured_query_parser_expression(&branch.result, problems)])); } parts.extend(else_result.iter().map(|inner| structured_query_parser_expression(inner, problems))); syntax_tree_node("case", "", parts) }
        // Arm for null tests - Purpose: Simple unary checks
        Expr::IsNull(inner) => syntax_tree_node("unary", "is_null", vec![structured_query_parser_expression(inner, problems)]),
        // Arm for everything else - Purpose: Report instead of guessing
        other => structured_query_parser_problem(problems, format!("{other:?}").split(['(', ' ']).next().unwrap_or("expression"), line),
    }
}

// Define a function called structured_query_parser_binary with the operands and the operator - Purpose: Convert a binary operator into whole-word nodes
fn structured_query_parser_binary(left: &Expr, op: &BinaryOperator, right: &Expr, problems: &mut Vec<CandidateProblem>, line: usize) -> SyntaxNode {
    // Convert both operands - Purpose: Build their trees
    let operands = vec![structured_query_parser_expression(left, problems), structured_query_parser_expression(right, problems)];
    // Conditional block: choose by operator - Purpose: Map to the same words Python uses
    match op {
        // Arm - Purpose: addition
        BinaryOperator::Plus => syntax_tree_node("binary", "add", operands),
        // Arm - Purpose: subtraction
        BinaryOperator::Minus => syntax_tree_node("binary", "subtract", operands),
        // Arm - Purpose: multiplication
        BinaryOperator::Multiply => syntax_tree_node("binary", "multiply", operands),
        // Arm - Purpose: division
        BinaryOperator::Divide => syntax_tree_node("binary", "divide", operands),
        // Arm - Purpose: remainder
        BinaryOperator::Modulo => syntax_tree_node("binary", "remainder", operands),
        // Arm - Purpose: logical and
        BinaryOperator::And => syntax_tree_node("binary", "and", operands),
        // Arm - Purpose: logical or
        BinaryOperator::Or => syntax_tree_node("binary", "or", operands),
        // Arm - Purpose: equality
        BinaryOperator::Eq => syntax_tree_node("compare", "equal", operands),
        // Arm - Purpose: inequality
        BinaryOperator::NotEq => syntax_tree_node("compare", "not_equal", operands),
        // Arm - Purpose: greater
        BinaryOperator::Gt => syntax_tree_node("compare", "greater", operands),
        // Arm - Purpose: less
        BinaryOperator::Lt => syntax_tree_node("compare", "less", operands),
        // Arm - Purpose: at least
        BinaryOperator::GtEq => syntax_tree_node("compare", "greater_or_equal", operands),
        // Arm - Purpose: at most
        BinaryOperator::LtEq => syntax_tree_node("compare", "less_or_equal", operands),
        // Arm for everything else - Purpose: Report instead of guessing
        other => structured_query_parser_problem(problems, &format!("operator {other}"), line),
    }
}

// Define a function called structured_query_parser_collect with a query and the candidate list - Purpose: Find every computed select item in a query and its nested queries
fn structured_query_parser_collect(query: &Query, candidates: &mut Vec<OperationCandidate>) {
    // Loop block: for each common table expression, collect inside it - Purpose: Computations hide in WITH clauses
    if let Some(with) = &query.with { for table in &with.cte_tables { structured_query_parser_collect(&table.query, candidates); } }
    // Collect from the body - Purpose: Select lists and set operations
    structured_query_parser_collect_set(&query.body, candidates);
}

// Define a function called structured_query_parser_collect_set with a set expression and the candidate list - Purpose: Walk select bodies and unions
fn structured_query_parser_collect_set(body: &SetExpr, candidates: &mut Vec<OperationCandidate>) {
    // Conditional block: choose by body kind - Purpose: Selects hold items, others nest
    match body {
        // Arm for a select - Purpose: Each computed item is a candidate
        SetExpr::Select(select) => { for item in &select.projection { let expression = match item { SelectItem::UnnamedExpr(inner) => inner, SelectItem::ExprWithAlias { expr, .. } => expr, _ => continue }; if matches!(expression, Expr::Identifier(_) | Expr::CompoundIdentifier(_) | Expr::Value(_)) { continue; } let mut problems = Vec::new(); let tree = structured_query_parser_expression(expression, &mut problems); let span = expression.span(); candidates.push(OperationCandidate { start_line: span.start.line as usize, end_line: (span.end.line as usize).max(span.start.line as usize), tree: syntax_tree_node("operation", "", vec![tree]), problems }); } }
        // Arm for a parenthesized query - Purpose: Recurse
        SetExpr::Query(inner) => structured_query_parser_collect(inner, candidates),
        // Arm for unions and similar - Purpose: Both sides
        SetExpr::SetOperation { left, right, .. } => { structured_query_parser_collect_set(left, candidates); structured_query_parser_collect_set(right, candidates); }
        // Arm for everything else - Purpose: Values lists hold no operations
        _ => {}
    }
}

// Define a function called structured_query_parser_parse with the text and its location - Purpose: Turn SQL text into operation candidates without running anything
pub fn structured_query_parser_parse(text: &str, location: &str) -> ParsedFile {
    // Create the answer - Purpose: Fill it in below
    let mut parsed = ParsedFile::default();
    // Create the dialect list - Purpose: Generic first, then Spark and Databricks flavors
    let dialects: Vec<Box<dyn Dialect>> = vec![Box::new(GenericDialect {}), Box::new(SparkSqlDialect {}), Box::new(DatabricksDialect {})];
    // Try each dialect in turn - Purpose: Accept any flavor that reads the text
    let attempt = dialects.iter().map(|dialect| Parser::parse_sql(dialect.as_ref(), text)).find(|result| result.is_ok());
    // Conditional block: if no dialect could read it, then warn - Purpose: Never skip silently
    let Some(Ok(statements)) = attempt else {
        // Build the warning location - Purpose: Say where
        let source_location = SourceLocation { location: location.to_string(), start_line: 1, end_line: text.lines().count().max(1), language: "structured_query_language".to_string() };
        // Add the warning - Purpose: Report the whole file
        parsed.warnings.push(fingerprint_record_warning("unparseable_operation", "warning", "the SQL text could not be parsed by any supported dialect", Some(source_location)));
        // Return the answer - Purpose: Nothing more can be done
        return parsed;
    };
    // Loop block: for each statement, collect queries - Purpose: Queries, views, and table creation hold select items
    for statement in &statements {
        // Conditional block: choose by statement kind - Purpose: Find the query inside
        match statement {
            // Arm for plain queries - Purpose: Collect
            Statement::Query(query) => structured_query_parser_collect(query, &mut parsed.candidates),
            // Arm for views - Purpose: Collect the defining query
            Statement::CreateView(view) => structured_query_parser_collect(&view.query, &mut parsed.candidates),
            // Arm for everything else - Purpose: No operations in other statements
            _ => {}
        }
    }
    // Return the answer - Purpose: Hand it to the pipeline
    parsed
}
