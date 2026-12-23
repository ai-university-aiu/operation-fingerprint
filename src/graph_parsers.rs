// Import the wire reader - Purpose: Decode protocol buffer files without any generated code or vendor software
use crate::protobuf_reader::{protobuf_reader_find, protobuf_reader_parse, protobuf_reader_text, WireField, WireValue};
// Import the candidate types - Purpose: Hand results to the pipeline
use crate::operation_candidate::{OperationCandidate, ParsedFile};
// Import the warning builder - Purpose: Report files that cannot be decoded
use crate::fingerprint_record::{fingerprint_record_warning, SourceLocation};
// Import the tree builders - Purpose: Build the common syntax tree
use crate::syntax_tree::{syntax_tree_leaf, syntax_tree_node, SyntaxNode};

// Name the plumbing operations that carry no computation - Purpose: Constants and wiring are not preprocessing operations
const PLUMBING_OPERATIONS: [&str; 10] = ["Const", "Placeholder", "PlaceholderWithDefault", "Identity", "NoOp", "VariableV2", "VarHandleOp", "ReadVariableOp", "Constant", "Shape"];
// Name the attributes that only describe data types - Purpose: Data types do not decide which operation this is
const TYPE_ATTRIBUTES: [&str; 6] = ["T", "Tshape", "Tidx", "dtype", "_class", "_output_shapes"];

// Define a function called graph_parsers_unreadable with a location, a language and a reason - Purpose: Build the warning for undecodable files
fn graph_parsers_unreadable(location: &str, language: &str, reason: &str) -> ParsedFile {
    // Build the location - Purpose: Say where
    let source_location = SourceLocation { location: location.to_string(), start_line: 1, end_line: 1, language: language.to_string() };
    // Return an answer holding one warning - Purpose: Never skip silently
    ParsedFile { warnings: vec![fingerprint_record_warning("unparseable_operation", "warning", reason, Some(source_location))], ..ParsedFile::default() }
}

// Define a function called graph_parsers_candidate with a prefix, an operation name, attributes and a position - Purpose: Build one candidate from one graph node
fn graph_parsers_candidate(prefix: &str, operation: &str, attributes: Vec<SyntaxNode>, position: usize) -> OperationCandidate {
    // Build the call node - Purpose: The alias table matches it as prefix.operation
    let call = syntax_tree_node("library_call", &format!("{prefix}.{operation}"), attributes);
    // Return the candidate - Purpose: The line is the node's position in the node list
    OperationCandidate { start_line: position, end_line: position, tree: syntax_tree_node("operation", "", vec![call]), problems: Vec::new() }
}

// Define a function called graph_parsers_onnx_attribute with the fields of one attribute message - Purpose: Convert one ONNX attribute into a keyword node
fn graph_parsers_onnx_attribute(fields: &[WireField]) -> Option<SyntaxNode> {
    // Read the name - Purpose: Attributes are named settings
    let name = protobuf_reader_text(protobuf_reader_find(fields, 1).first()?)?;
    // Read the value by kind - Purpose: Float, integer or string
    let value = if let Some(WireValue::Fixed32(bits)) = protobuf_reader_find(fields, 2).first() { syntax_tree_leaf("number", &format!("{}", f32::from_bits(*bits))) } else if let Some(WireValue::Varint(number)) = protobuf_reader_find(fields, 3).first() { syntax_tree_leaf("number", &(*number as i64).to_string()) } else if let Some(text) = protobuf_reader_find(fields, 4).first().and_then(|raw| protobuf_reader_text(raw)) { syntax_tree_leaf("string", &text) } else { return None };
    // Return the keyword node - Purpose: Same shape as Python keyword arguments
    Some(syntax_tree_node("keyword", &name, vec![value]))
}

// Define a function called graph_parsers_onnx_parse with the bytes and the location - Purpose: Read the nodes of an ONNX model without any ONNX software
pub fn graph_parsers_onnx_parse(bytes: &[u8], location: &str) -> ParsedFile {
    // Decode the model message - Purpose: Fail clearly on malformed bytes
    let Some(model) = protobuf_reader_parse(bytes) else { return graph_parsers_unreadable(location, "onnx_graph", "the file is not a valid protocol buffer message") };
    // Find the graph message - Purpose: Field seven of the model
    let Some(WireValue::Bytes(graph_bytes)) = protobuf_reader_find(&model, 7).first().cloned().cloned() else { return graph_parsers_unreadable(location, "onnx_graph", "the file holds no ONNX graph") };
    // Decode the graph - Purpose: Nodes are field one
    let Some(graph) = protobuf_reader_parse(&graph_bytes) else { return graph_parsers_unreadable(location, "onnx_graph", "the ONNX graph is malformed") };
    // Create the answer - Purpose: Fill it below
    let mut parsed = ParsedFile::default();
    // Loop block: for each node with its position, convert it - Purpose: Every non-plumbing node is a candidate
    for (index, node) in protobuf_reader_find(&graph, 1).into_iter().enumerate() {
        // Decode the node - Purpose: Skip malformed nodes with a warning
        let Some(fields) = (if let WireValue::Bytes(raw) = node { protobuf_reader_parse(raw) } else { None }) else { parsed.warnings.push(fingerprint_record_warning("unparseable_operation", "warning", &format!("ONNX node {} is malformed", index + 1), None)); continue };
        // Read the operation name - Purpose: Field four
        let Some(operation) = protobuf_reader_find(&fields, 4).first().and_then(|raw| protobuf_reader_text(raw)) else { continue };
        // Skip plumbing - Purpose: Constants are not operations
        if PLUMBING_OPERATIONS.contains(&operation.as_str()) { continue; }
        // Read the attributes - Purpose: Field five
        let attributes = protobuf_reader_find(&fields, 5).into_iter().filter_map(|raw| if let WireValue::Bytes(bytes) = raw { protobuf_reader_parse(bytes) } else { None }).filter_map(|fields| graph_parsers_onnx_attribute(&fields)).collect();
        // Add the candidate - Purpose: Keep node order
        parsed.candidates.push(graph_parsers_candidate("onnx", &operation, attributes, index + 1));
    }
    // Return the answer - Purpose: Hand it to the pipeline
    parsed
}

// Define a function called graph_parsers_tensorflow_attribute with one map entry - Purpose: Convert one TensorFlow attribute into a keyword node
fn graph_parsers_tensorflow_attribute(entry: &[WireField]) -> Option<SyntaxNode> {
    // Read the name - Purpose: Map key
    let name = protobuf_reader_text(protobuf_reader_find(entry, 1).first()?)?;
    // Skip data type attributes - Purpose: They do not decide the operation
    if TYPE_ATTRIBUTES.contains(&name.as_str()) { return None; }
    // Decode the attribute value message - Purpose: Map value
    let WireValue::Bytes(raw) = protobuf_reader_find(entry, 2).first().cloned()? else { return None };
    // Parse it - Purpose: Read its fields
    let value = protobuf_reader_parse(raw)?;
    // Read by kind - Purpose: string, integer, float, boolean
    let node = if let Some(text) = protobuf_reader_find(&value, 2).first().and_then(|inner| protobuf_reader_text(inner)) { syntax_tree_leaf("string", &text) } else if let Some(WireValue::Varint(number)) = protobuf_reader_find(&value, 3).first() { syntax_tree_leaf("number", &(*number as i64).to_string()) } else if let Some(WireValue::Fixed32(bits)) = protobuf_reader_find(&value, 4).first() { syntax_tree_leaf("number", &format!("{}", f32::from_bits(*bits))) } else if let Some(WireValue::Varint(flag)) = protobuf_reader_find(&value, 5).first() { syntax_tree_leaf("boolean", if *flag != 0 { "true" } else { "false" }) } else { return None };
    // Return the keyword node - Purpose: Same shape as Python keyword arguments
    Some(syntax_tree_node("keyword", &name, vec![node]))
}

// Define a function called graph_parsers_graph_def_nodes with bytes - Purpose: Read the node messages of a TensorFlow GraphDef
fn graph_parsers_graph_def_nodes(bytes: &[u8]) -> Option<Vec<Vec<WireField>>> {
    // Decode the message - Purpose: Fail on malformed bytes
    let fields = protobuf_reader_parse(bytes)?;
    // Decode every node - Purpose: Nodes are field one
    protobuf_reader_find(&fields, 1).into_iter().map(|raw| if let WireValue::Bytes(inner) = raw { protobuf_reader_parse(inner) } else { None }).collect()
}

// Define a function called graph_parsers_tensorflow_parse with the bytes and the location - Purpose: Read the nodes of a TensorFlow graph file without TensorFlow
pub fn graph_parsers_tensorflow_parse(bytes: &[u8], location: &str) -> ParsedFile {
    // Try the bytes as a plain graph - Purpose: Exported graph definitions
    let mut nodes = graph_parsers_graph_def_nodes(bytes).filter(|nodes| nodes.iter().any(|node| !protobuf_reader_find(node, 2).is_empty()));
    // Conditional block: if that failed, try a saved model wrapper - Purpose: Saved models hold meta graphs holding graph definitions
    if nodes.is_none() {
        // Decode the wrapper - Purpose: Meta graphs are field two
        let wrapper = protobuf_reader_parse(bytes).unwrap_or_default();
        // Search each meta graph for a graph definition - Purpose: Field two of the meta graph
        nodes = protobuf_reader_find(&wrapper, 2).into_iter().filter_map(|raw| if let WireValue::Bytes(inner) = raw { protobuf_reader_parse(inner) } else { None }).find_map(|meta| protobuf_reader_find(&meta, 2).first().and_then(|graph| if let WireValue::Bytes(inner) = graph { graph_parsers_graph_def_nodes(inner) } else { None }));
    }
    // Conditional block: if nothing decoded, then warn - Purpose: Never skip silently
    let Some(nodes) = nodes else { return graph_parsers_unreadable(location, "tensorflow_graph", "the file is not a readable TensorFlow graph or saved model") };
    // Create the answer - Purpose: Fill it below
    let mut parsed = ParsedFile::default();
    // Loop block: for each node with its position, convert it - Purpose: Every non-plumbing node is a candidate
    for (index, fields) in nodes.iter().enumerate() {
        // Read the operation name - Purpose: Field two
        let Some(operation) = protobuf_reader_find(fields, 2).first().and_then(|raw| protobuf_reader_text(raw)) else { continue };
        // Skip plumbing - Purpose: Constants are not operations
        if PLUMBING_OPERATIONS.contains(&operation.as_str()) { continue; }
        // Read the attributes - Purpose: Field five holds map entries
        let mut attributes: Vec<SyntaxNode> = protobuf_reader_find(fields, 5).into_iter().filter_map(|raw| if let WireValue::Bytes(bytes) = raw { protobuf_reader_parse(bytes) } else { None }).filter_map(|entry| graph_parsers_tensorflow_attribute(&entry)).collect();
        // Sort the attributes by name - Purpose: Map order is not guaranteed
        attributes.sort_by(|left, right| left.value.cmp(&right.value));
        // Add the candidate - Purpose: Keep node order
        parsed.candidates.push(graph_parsers_candidate("tensorflow_graph", &operation, attributes, index + 1));
    }
    // Return the answer - Purpose: Hand it to the pipeline
    parsed
}
