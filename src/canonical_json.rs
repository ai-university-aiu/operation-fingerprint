// Import the serde traits - Purpose: Convert any record into plain JSON data first
use serde::Serialize;
// Import the JSON value type - Purpose: Work on documents of any shape
use serde_json::Value;

// Define a function called canonical_json_value with any serializable item - Purpose: Turn a record into plain data for writing
pub fn canonical_json_value<T: Serialize>(item: &T) -> Value {
    // Convert and fall back to null on failure - Purpose: Serialization of our own plain records cannot fail in practice
    serde_json::to_value(item).unwrap_or(Value::Null)
}

// Define a function called canonical_json_string_text with a text - Purpose: Escape a string exactly one way everywhere
fn canonical_json_string_text(text: &str) -> String {
    // Return the quoted and escaped text - Purpose: Reuse the standard JSON string rules
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_string())
}

// Define a function called canonical_json_compact with a value - Purpose: Write keys in ascending order with no extra whitespace
pub fn canonical_json_compact(value: &Value) -> String {
    // Conditional block: choose by the kind of value - Purpose: Handle each JSON shape
    match value {
        // Arm for arrays - Purpose: Write items in their given order
        Value::Array(items) => format!("[{}]", items.iter().map(canonical_json_compact).collect::<Vec<_>>().join(",")),
        // Arm for objects - Purpose: Write keys sorted so the text never depends on insertion order
        Value::Object(map) => {
            // Create a sorted list of keys - Purpose: Fix the key order
            let mut keys: Vec<&String> = map.keys().collect();
            // Sort the keys - Purpose: Ascending order of text
            keys.sort();
            // Build each member text - Purpose: Pair each key with its value
            let members: Vec<String> = keys.iter().map(|key| format!("{}:{}", canonical_json_string_text(key), canonical_json_compact(&map[*key]))).collect();
            // Return the braces around the members - Purpose: Finish the object
            format!("{{{}}}", members.join(","))
        }
        // Arm for strings - Purpose: Use the shared escaping
        Value::String(text) => canonical_json_string_text(text),
        // Arm for everything else - Purpose: Numbers, booleans and null print the standard way
        other => other.to_string(),
    }
}

// Define a function called canonical_json_is_scalar_list with a value - Purpose: Decide whether an array can stay on one line
fn canonical_json_is_scalar_list(items: &[Value]) -> bool {
    // Return true when every item is a number - Purpose: Keep long signatures readable
    !items.is_empty() && items.iter().all(|item| item.is_number())
}

// Define a function called canonical_json_pretty_array with items, an indentation and an output - Purpose: Write a non-empty array one item per line
fn canonical_json_pretty_array(items: &[Value], indent: usize, output: &mut String) {
    // Create the child padding - Purpose: Two spaces per level
    let child_pad = "  ".repeat(indent + 1);
    // Open the bracket - Purpose: Start the array
    output.push_str("[\n");
    // Loop block: for each item with its position, write it - Purpose: Emit all items
    for (position, item) in items.iter().enumerate() {
        // Write the padding - Purpose: Indent the item
        output.push_str(&child_pad);
        // Write the item - Purpose: Recurse into it
        canonical_json_pretty_inner(item, indent + 1, output);
        // Write a comma unless last - Purpose: Separate items
        output.push_str(if position + 1 < items.len() { ",\n" } else { "\n" });
    }
    // Close the bracket - Purpose: End the array
    output.push_str(&format!("{}]", "  ".repeat(indent)));
}

// Define a function called canonical_json_pretty_object with a map, an indentation and an output - Purpose: Write a non-empty object with sorted keys
fn canonical_json_pretty_object(map: &serde_json::Map<String, Value>, indent: usize, output: &mut String) {
    // Create the child padding - Purpose: Two spaces per level
    let child_pad = "  ".repeat(indent + 1);
    // Create a sorted list of keys - Purpose: Fix the key order
    let mut keys: Vec<&String> = map.keys().collect();
    // Sort the keys - Purpose: Ascending order of text
    keys.sort();
    // Open the brace - Purpose: Start the object
    output.push_str("{\n");
    // Loop block: for each key with its position, write the member - Purpose: Emit all members
    for (position, key) in keys.iter().enumerate() {
        // Write the padding and key - Purpose: Start the member
        output.push_str(&format!("{child_pad}{}: ", canonical_json_string_text(key)));
        // Write the value - Purpose: Recurse into it
        canonical_json_pretty_inner(&map[*key], indent + 1, output);
        // Write a comma unless last - Purpose: Separate members
        output.push_str(if position + 1 < keys.len() { ",\n" } else { "\n" });
    }
    // Close the brace - Purpose: End the object
    output.push_str(&format!("{}}}", "  ".repeat(indent)));
}

// Define a function called canonical_json_pretty_inner with a value, an indentation and an output - Purpose: Write readable sorted JSON
fn canonical_json_pretty_inner(value: &Value, indent: usize, output: &mut String) {
    // Conditional block: choose by the kind of value - Purpose: Handle each JSON shape
    match value {
        // Arm for number lists - Purpose: Keep them on one line
        Value::Array(items) if canonical_json_is_scalar_list(items) => output.push_str(&canonical_json_compact(value).replace(',', ", ")),
        // Arm for empty arrays - Purpose: Print the short form
        Value::Array(items) if items.is_empty() => output.push_str("[]"),
        // Arm for other arrays - Purpose: One item per line
        Value::Array(items) => canonical_json_pretty_array(items, indent, output),
        // Arm for empty objects - Purpose: Print the short form
        Value::Object(map) if map.is_empty() => output.push_str("{}"),
        // Arm for objects - Purpose: Sorted keys, one member per line
        Value::Object(map) => canonical_json_pretty_object(map, indent, output),
        // Arm for scalars - Purpose: Use the compact scalar text
        other => output.push_str(&canonical_json_compact(other)),
    }
}

// Define a function called canonical_json_pretty with a value - Purpose: Produce the exact bytes every command writes
pub fn canonical_json_pretty(value: &Value) -> String {
    // Create the output text - Purpose: Collect the pieces
    let mut output = String::new();
    // Write the document - Purpose: Fill the output
    canonical_json_pretty_inner(value, 0, &mut output);
    // Add the final newline - Purpose: End the file the usual way
    output.push('\n');
    // Return the text - Purpose: Hand the caller the bytes
    output
}
