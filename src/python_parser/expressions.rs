// Import the Python syntax types - Purpose: Read the expressions the parser built
use rustpython_parser::ast::{self, Expr, Ranged};
// Import the context and line helper - Purpose: Share imports, constants and problem reports
use super::{python_parser_line_of, PythonContext};
// Import the problem type - Purpose: Report dynamic reflection and unsupported constructs
use crate::operation_candidate::CandidateProblem;
// Import the tree builders - Purpose: Build the common syntax tree
use crate::syntax_tree::{syntax_tree_leaf, syntax_tree_node, SyntaxNode};

// Name the builtin functions kept by name - Purpose: They carry meaning, unlike local variable names
const BUILTIN_NAMES: [&str; 22] = ["len", "sum", "min", "max", "abs", "float", "int", "range", "round", "pow", "sorted", "list", "tuple", "dict", "set", "bool", "str", "zip", "enumerate", "map", "filter", "any"];
// Name the dynamic reflection functions - Purpose: Report them instead of guessing what they do
const DYNAMIC_NAMES: [&str; 9] = ["eval", "exec", "compile", "__import__", "getattr", "setattr", "globals", "locals", "vars"];

// Define a function called python_parser_report with a context, a code, a message and an expression - Purpose: Record a problem with its line
pub fn python_parser_report(context: &mut PythonContext, code: &str, message: &str, offset: usize) {
    // Compute the line - Purpose: Point at the cause
    let line = python_parser_line_of(context, offset);
    // Add the problem - Purpose: Never skip silently
    context.problems.push(CandidateProblem { warning_code: code.to_string(), message: message.to_string(), line });
}

// Define a function called python_parser_unsupported with a context, a description and an offset - Purpose: Mark a construct the converter does not understand
pub fn python_parser_unsupported(context: &mut PythonContext, what: &str, offset: usize) -> SyntaxNode {
    // Record the problem - Purpose: Report it with its line
    python_parser_report(context, "unparseable_operation", &format!("the construct {what} is not supported by the normalizer"), offset);
    // Return a marker node - Purpose: Keep the tree well formed
    syntax_tree_leaf("unsupported", what)
}

// Define a function called python_parser_start with an expression - Purpose: Read the start offset of an expression
fn python_parser_start(expression: &Expr) -> usize {
    // Return the start offset - Purpose: Used for line numbers
    u32::from(expression.range().start()) as usize
}

// Define a function called python_parser_convert_name with the name data and a context - Purpose: Decide what a bare name means
fn python_parser_convert_name(name: &ast::ExprName, context: &mut PythonContext, offset: usize) -> SyntaxNode {
    // Read the identifier text - Purpose: Work with plain text
    let identifier = name.id.as_str();
    // Conditional block: if the name is being assigned, then it is a local variable - Purpose: Remember locals so they shadow imports and constants
    if matches!(name.ctx, ast::ExprContext::Store) {
        // Remember the local - Purpose: Later reads are locals too
        context.locals.insert(identifier.to_string());
        // Return the variable - Purpose: Renamed later
        return syntax_tree_leaf("variable", identifier);
    }
    // Conditional block: if the name is a known local, then it is a variable - Purpose: Locals win over imports
    if context.locals.contains(identifier) {
        // Return the variable - Purpose: Renamed later
        return syntax_tree_leaf("variable", identifier);
    }
    // Conditional block: if the name was imported, then use its full library path - Purpose: Make np.mean and numpy.mean agree
    if let Some(path) = context.imports.get(identifier) {
        // Return the qualified name - Purpose: Library calls are matched by it
        return syntax_tree_leaf("qualified_name", path);
    }
    // Conditional block: if the name is a module-level constant, then substitute its value - Purpose: A named constant equals the literal
    if let Some(constant) = context.constants.get(identifier) {
        // Return the value - Purpose: Replace the name
        return constant.clone();
    }
    // Conditional block: if the name is dynamic reflection, then report it - Purpose: Never skip eval and friends silently
    if DYNAMIC_NAMES.contains(&identifier) {
        // Report it - Purpose: Name the construct and its line
        python_parser_report(context, "dynamic_reflection", &format!("dynamic reflection through {identifier}"), offset);
        // Return the marker - Purpose: Keep the tree well formed
        return syntax_tree_leaf("dynamic", identifier);
    }
    // Conditional block: if the name is a builtin, then keep it by name - Purpose: Builtins carry meaning
    if BUILTIN_NAMES.contains(&identifier) {
        // Return the builtin - Purpose: Kept verbatim
        return syntax_tree_leaf("builtin", identifier);
    }
    // Return a variable - Purpose: Unknown names are treated as variables and renamed
    syntax_tree_leaf("variable", identifier)
}

// Define a function called python_parser_convert_constant with a constant - Purpose: Turn literal values into constant nodes
fn python_parser_convert_constant(constant: &ast::Constant) -> SyntaxNode {
    // Conditional block: choose by literal kind - Purpose: Keep each kind distinct
    match constant {
        // Arm for none - Purpose: The none value
        ast::Constant::None => syntax_tree_leaf("none", "none"),
        // Arm for booleans - Purpose: Lowercase text
        ast::Constant::Bool(flag) => syntax_tree_leaf("boolean", if *flag { "true" } else { "false" }),
        // Arm for text - Purpose: Strings
        ast::Constant::Str(text) => syntax_tree_leaf("string", text),
        // Arm for integers - Purpose: Numbers
        ast::Constant::Int(number) => syntax_tree_leaf("number", &number.to_string()),
        // Arm for floats - Purpose: Numbers
        ast::Constant::Float(number) => syntax_tree_leaf("number", &format!("{number}")),
        // Arm for tuples of constants - Purpose: Keep them as tuples
        ast::Constant::Tuple(items) => syntax_tree_node("tuple", "", items.iter().map(python_parser_convert_constant).collect()),
        // Arm for bytes - Purpose: Keep as text
        ast::Constant::Bytes(bytes) => syntax_tree_leaf("string", &String::from_utf8_lossy(bytes)),
        // Arm for anything else - Purpose: Complex numbers and ellipsis are rare
        other => syntax_tree_leaf("other_constant", &format!("{other:?}")),
    }
}

// Define a function called python_parser_operator_name with an operator - Purpose: Give arithmetic operators whole-word names
fn python_parser_operator_name(operator: &ast::Operator) -> &'static str {
    // Conditional block: choose by operator - Purpose: Map each one to a word
    match operator {
        // Arm - Purpose: addition
        ast::Operator::Add => "add",
        // Arm - Purpose: subtraction
        ast::Operator::Sub => "subtract",
        // Arm - Purpose: multiplication
        ast::Operator::Mult => "multiply",
        // Arm - Purpose: matrix multiplication
        ast::Operator::MatMult => "matrix_multiply",
        // Arm - Purpose: division
        ast::Operator::Div => "divide",
        // Arm - Purpose: remainder
        ast::Operator::Mod => "remainder",
        // Arm - Purpose: power
        ast::Operator::Pow => "power",
        // Arm - Purpose: left shift
        ast::Operator::LShift => "shift_left",
        // Arm - Purpose: right shift
        ast::Operator::RShift => "shift_right",
        // Arm - Purpose: bitwise or
        ast::Operator::BitOr => "bit_or",
        // Arm - Purpose: bitwise exclusive or
        ast::Operator::BitXor => "bit_xor",
        // Arm - Purpose: bitwise and
        ast::Operator::BitAnd => "bit_and",
        // Arm - Purpose: floor division
        ast::Operator::FloorDiv => "floor_divide",
    }
}

// Define a function called python_parser_operator_word with an operator - Purpose: Share operator names with statements
pub fn python_parser_operator_word(operator: &ast::Operator) -> &'static str {
    // Return the name - Purpose: One mapping for expressions and statements
    python_parser_operator_name(operator)
}

// Define a function called python_parser_compare_name with a comparison operator - Purpose: Give comparisons whole-word names
fn python_parser_compare_name(operator: &ast::CmpOp) -> &'static str {
    // Conditional block: choose by operator - Purpose: Map each one to a word
    match operator {
        // Arm - Purpose: equal
        ast::CmpOp::Eq => "equal",
        // Arm - Purpose: not equal
        ast::CmpOp::NotEq => "not_equal",
        // Arm - Purpose: less than
        ast::CmpOp::Lt => "less",
        // Arm - Purpose: at most
        ast::CmpOp::LtE => "less_or_equal",
        // Arm - Purpose: greater than
        ast::CmpOp::Gt => "greater",
        // Arm - Purpose: at least
        ast::CmpOp::GtE => "greater_or_equal",
        // Arm - Purpose: identity
        ast::CmpOp::Is => "is",
        // Arm - Purpose: not identity
        ast::CmpOp::IsNot => "is_not",
        // Arm - Purpose: membership
        ast::CmpOp::In => "in",
        // Arm - Purpose: non-membership
        ast::CmpOp::NotIn => "not_in",
    }
}

// Define a function called python_parser_convert_arguments with a call and a context - Purpose: Wrap positional and keyword arguments
fn python_parser_convert_arguments(call: &ast::ExprCall, context: &mut PythonContext) -> Vec<SyntaxNode> {
    // Create the list - Purpose: Collect wrapped arguments
    let mut arguments = Vec::new();
    // Loop block: for each positional argument with its index, wrap it - Purpose: Keep position information
    for (index, argument) in call.args.iter().enumerate() {
        // Convert the argument - Purpose: Build its tree
        let converted = python_parser_convert_expression(argument, context);
        // Wrap it with its index - Purpose: Positional arguments are named by position
        arguments.push(syntax_tree_node("argument", &index.to_string(), vec![converted]));
    }
    // Loop block: for each keyword argument, wrap it - Purpose: Keep names of settings
    for keyword in &call.keywords {
        // Convert the value - Purpose: Build its tree
        let converted = python_parser_convert_expression(&keyword.value, context);
        // Choose the name or the unpacking marker - Purpose: Double-star arguments have no name
        let name = keyword.arg.as_ref().map(|identifier| identifier.as_str().to_string()).unwrap_or_else(|| "**".to_string());
        // Wrap it - Purpose: Keep the name
        arguments.push(syntax_tree_node(if name == "**" { "unpacked_keywords" } else { "keyword" }, &name, vec![converted]));
    }
    // Return the list - Purpose: Hand it to the caller
    arguments
}

// Define a function called python_parser_convert_call with a call and a context - Purpose: Classify a call as library, method, builtin, dynamic or local
fn python_parser_convert_call(call: &ast::ExprCall, context: &mut PythonContext) -> SyntaxNode {
    // Convert the called expression - Purpose: Learn what is being called
    let function = python_parser_convert_expression(&call.func, context);
    // Convert the arguments - Purpose: Build the argument nodes
    let arguments = python_parser_convert_arguments(call, context);
    // Conditional block: choose by what is called - Purpose: Give each case its own node kind
    match function.kind.as_str() {
        // Arm for library functions - Purpose: These are matched against the alias table
        "qualified_name" => syntax_tree_node("library_call", &function.value, arguments),
        // Arm for methods - Purpose: Keep the receiver as the first child
        "attribute" => syntax_tree_node("method_call", &function.value, function.children.into_iter().chain(arguments).collect()),
        // Arm for builtins - Purpose: Keep the builtin name
        "builtin" => syntax_tree_node("builtin_call", &function.value, arguments),
        // Arm for dynamic reflection - Purpose: Already reported
        "dynamic" => syntax_tree_node("dynamic_call", &function.value, arguments),
        // Arm for everything else - Purpose: Calls to local functions
        _ => syntax_tree_node("local_call", "", std::iter::once(function).chain(arguments).collect()),
    }
}

// Define a function called python_parser_convert_list with items and a context - Purpose: Convert a sequence of expressions
fn python_parser_convert_list(items: &[Expr], context: &mut PythonContext) -> Vec<SyntaxNode> {
    // Return the converted items - Purpose: Preserve order
    items.iter().map(|item| python_parser_convert_expression(item, context)).collect()
}

// Define a function called python_parser_convert_expression with an expression and a context - Purpose: Convert any Python expression into the common tree
pub fn python_parser_convert_expression(expression: &Expr, context: &mut PythonContext) -> SyntaxNode {
    // Compute the offset - Purpose: Used for problem lines
    let offset = python_parser_start(expression);
    // Conditional block: choose by expression kind - Purpose: One case per supported kind
    match expression {
        // Arm for names - Purpose: Resolve through imports and constants
        Expr::Name(name) => python_parser_convert_name(name, context, offset),
        // Arm for constants - Purpose: Literals
        Expr::Constant(constant) => python_parser_convert_constant(&constant.value),
        // Arm for attributes - Purpose: Extend library paths or keep attribute access
        Expr::Attribute(attribute) => {
            // Convert the object - Purpose: Learn what it is
            let object = python_parser_convert_expression(&attribute.value, context);
            // Conditional block: if the object is a library path, then extend it - Purpose: Build np.linalg.norm style paths
            if object.kind == "qualified_name" {
                // Return the longer path - Purpose: Qualified names are matched whole
                syntax_tree_leaf("qualified_name", &format!("{}.{}", object.value, attribute.attr.as_str()))
            // Conditional block: otherwise keep the attribute - Purpose: Methods and fields of local objects
            } else {
                // Return the attribute node - Purpose: Keep the object as the child
                syntax_tree_node("attribute", attribute.attr.as_str(), vec![object])
            }
        }
        // Arm for calls - Purpose: Classify and convert
        Expr::Call(call) => python_parser_convert_call(call, context),
        // Arm for arithmetic - Purpose: Binary nodes named by whole words
        Expr::BinOp(binary) => syntax_tree_node("binary", python_parser_operator_name(&binary.op), vec![python_parser_convert_expression(&binary.left, context), python_parser_convert_expression(&binary.right, context)]),
        // Arm for boolean operators - Purpose: Keep them as n-ary nodes
        Expr::BoolOp(boolean) => syntax_tree_node("binary", if matches!(boolean.op, ast::BoolOp::And) { "and" } else { "or" }, python_parser_convert_list(&boolean.values, context)),
        // Arm for unary operators - Purpose: Fold negative numbers into the constant
        Expr::UnaryOp(unary) => python_parser_convert_unary(unary, context),
        // Arm for comparisons - Purpose: Keep operator words and all operands
        Expr::Compare(compare) => {
            // Collect the operator words - Purpose: Chained comparisons carry several
            let words: Vec<&str> = compare.ops.iter().map(python_parser_compare_name).collect();
            // Collect all operands - Purpose: Left then comparators
            let operands = std::iter::once(python_parser_convert_expression(&compare.left, context)).chain(python_parser_convert_list(&compare.comparators, context)).collect();
            // Return the node - Purpose: One node per comparison chain
            syntax_tree_node("compare", &words.join("_"), operands)
        }
        // Arm for containers, subscripts and other compound forms - Purpose: Handled by a second function to keep this one short
        Expr::List(_) | Expr::Tuple(_) | Expr::Set(_) | Expr::Subscript(_) | Expr::Slice(_) | Expr::IfExp(_) | Expr::Starred(_) | Expr::JoinedStr(_) | Expr::FormattedValue(_) | Expr::Dict(_) => python_parser_convert_compound(expression, context, offset),
        // Arm for lambdas - Purpose: Parameters and body
        Expr::Lambda(lambda) => python_parser_convert_lambda(lambda, context),
        // Arm for comprehensions - Purpose: Element and generators
        Expr::ListComp(comprehension) => python_parser_convert_comprehension("list_comprehension", &comprehension.elt, &comprehension.generators, context),
        // Arm for set comprehensions - Purpose: Element and generators
        Expr::SetComp(comprehension) => python_parser_convert_comprehension("set_comprehension", &comprehension.elt, &comprehension.generators, context),
        // Arm for generator expressions - Purpose: Element and generators
        Expr::GeneratorExp(comprehension) => python_parser_convert_comprehension("generator_expression", &comprehension.elt, &comprehension.generators, context),
        // Arm for everything else - Purpose: Report instead of guessing
        other => python_parser_unsupported(context, &format!("{:?}", other).split(['(', ' ']).next().unwrap_or("expression").to_string(), offset),
    }
}

// Define a function called python_parser_convert_compound with an expression, a context and an offset - Purpose: Convert containers, subscripts, conditionals and formatted strings
fn python_parser_convert_compound(expression: &Expr, context: &mut PythonContext, offset: usize) -> SyntaxNode {
    // Conditional block: choose by expression kind - Purpose: One case per compound kind
    match expression {
        // Arm for lists - Purpose: Sequences
        Expr::List(list) => syntax_tree_node("list", "", python_parser_convert_list(&list.elts, context)),
        // Arm for tuples - Purpose: Sequences
        Expr::Tuple(tuple) => syntax_tree_node("tuple", "", python_parser_convert_list(&tuple.elts, context)),
        // Arm for sets - Purpose: Sequences
        Expr::Set(set) => syntax_tree_node("set", "", python_parser_convert_list(&set.elts, context)),
        // Arm for subscripts - Purpose: Indexing and slicing
        Expr::Subscript(subscript) => syntax_tree_node("subscript", "", vec![python_parser_convert_expression(&subscript.value, context), python_parser_convert_expression(&subscript.slice, context)]),
        // Arm for slices - Purpose: Lower, upper, step with none for missing
        Expr::Slice(slice) => syntax_tree_node("slice", "", [&slice.lower, &slice.upper, &slice.step].iter().map(|part| part.as_ref().map(|inner| python_parser_convert_expression(inner, context)).unwrap_or_else(|| syntax_tree_leaf("none", "none"))).collect()),
        // Arm for conditional expressions - Purpose: Test, then value, then other value
        Expr::IfExp(conditional) => syntax_tree_node("conditional", "", vec![python_parser_convert_expression(&conditional.test, context), python_parser_convert_expression(&conditional.body, context), python_parser_convert_expression(&conditional.orelse, context)]),
        // Arm for starred expressions - Purpose: Unpacking
        Expr::Starred(starred) => syntax_tree_node("unpacked", "positional", vec![python_parser_convert_expression(&starred.value, context)]),
        // Arm for formatted strings - Purpose: Keep their parts
        Expr::JoinedStr(joined) => syntax_tree_node("formatted_string", "", python_parser_convert_list(&joined.values, context)),
        // Arm for formatted values - Purpose: The expression inside braces
        Expr::FormattedValue(formatted) => python_parser_convert_expression(&formatted.value, context),
        // Arm for dictionaries - Purpose: Pairs
        Expr::Dict(dictionary) => syntax_tree_node("dictionary", "", dictionary.keys.iter().zip(&dictionary.values).map(|(key, value)| syntax_tree_node("pair", "", vec![key.as_ref().map(|inner| python_parser_convert_expression(inner, context)).unwrap_or_else(|| syntax_tree_leaf("none", "none")), python_parser_convert_expression(value, context)])).collect()),
        // Arm for anything else - Purpose: Report instead of guessing
        _ => python_parser_unsupported(context, "expression", offset),
    }
}

// Define a function called python_parser_convert_unary with a unary expression and a context - Purpose: Handle negation and logical not
fn python_parser_convert_unary(unary: &ast::ExprUnaryOp, context: &mut PythonContext) -> SyntaxNode {
    // Convert the operand - Purpose: Build its tree
    let operand = python_parser_convert_expression(&unary.operand, context);
    // Conditional block: if negating a number, then fold the sign into the number - Purpose: Make -1 one constant
    if matches!(unary.op, ast::UnaryOp::USub) && operand.kind == "number" {
        // Return the negative number - Purpose: One canonical constant
        return syntax_tree_leaf("number", &format!("-{}", operand.value));
    }
    // Choose the word - Purpose: Name the operator
    let word = match unary.op { ast::UnaryOp::Not => "not", ast::UnaryOp::USub => "negate", ast::UnaryOp::UAdd => "plus", ast::UnaryOp::Invert => "invert" };
    // Return the unary node - Purpose: Keep the operand
    syntax_tree_node("unary", word, vec![operand])
}

// Define a function called python_parser_convert_lambda with a lambda and a context - Purpose: Convert an anonymous function
fn python_parser_convert_lambda(lambda: &ast::ExprLambda, context: &mut PythonContext) -> SyntaxNode {
    // Convert the parameters - Purpose: Names are renamed later
    let mut children = super::statements::python_parser_convert_parameters(&lambda.args, context);
    // Convert the body - Purpose: The meaning of the lambda
    children.push(python_parser_convert_expression(&lambda.body, context));
    // Return the lambda node - Purpose: Keep it as one piece
    syntax_tree_node("lambda", "", children)
}

// Define a function called python_parser_convert_comprehension with a kind, an element, generators and a context - Purpose: Convert comprehensions
fn python_parser_convert_comprehension(kind: &str, element: &Expr, generators: &[ast::Comprehension], context: &mut PythonContext) -> SyntaxNode {
    // Create the children list - Purpose: Generators come before the element so names are seen first
    let mut children = Vec::new();
    // Loop block: for each generator, convert its parts - Purpose: Target, iterable, conditions
    for generator in generators {
        // Convert the target, iterable and conditions - Purpose: Build the generator node
        let mut parts = vec![python_parser_convert_expression(&generator.target, context), python_parser_convert_expression(&generator.iter, context)];
        // Add the conditions - Purpose: Keep filters
        parts.extend(python_parser_convert_list(&generator.ifs, context));
        // Add the generator - Purpose: Keep order
        children.push(syntax_tree_node("generator", "", parts));
    }
    // Add the element - Purpose: What each step produces
    children.push(python_parser_convert_expression(element, context));
    // Return the node - Purpose: One piece
    syntax_tree_node(kind, "", children)
}
