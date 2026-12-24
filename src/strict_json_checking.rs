// Import the serde traits we need - Purpose: Walk a whole JSON document without keeping its values
use serde::de::{Deserialize, Deserializer, Error as DeserializationError, IgnoredAny, MapAccess, SeqAccess, Visitor};
// Import the set type - Purpose: Remember the keys of one object
use std::collections::HashSet;
// Import the formatting type - Purpose: Describe what the visitor expects
use std::fmt;

// Name the start of the message - Purpose: Tell a refusal for a repeated key from every other kind of reading problem
const REPEATED_KEY_MARKER: &str = "repeated key ";

// Define a record called Walk - Purpose: A value that is read and thrown away while every object inside it is checked
struct Walk;

// Define a record called WalkVisitor - Purpose: Describe how each kind of JSON item is walked
struct WalkVisitor;

// Implement reading for the walk - Purpose: Let serde drive the walk through nested items
impl<'de> Deserialize<'de> for Walk {
    // Define the function - Purpose: Ask for whatever item comes next
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Walk, D::Error> {
        // Walk the next item - Purpose: The visitor decides what to do with each kind
        deserializer.deserialize_any(WalkVisitor)
    }
}

// Implement the visitor - Purpose: Check every object for repeated keys and ignore everything else
impl<'de> Visitor<'de> for WalkVisitor {
    // Name the produced type - Purpose: Nothing is kept
    type Value = Walk;

    // Define the description - Purpose: Required by serde for error messages
    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        // Write the description - Purpose: Any JSON item is acceptable
        formatter.write_str("any JSON value")
    }

    // Define the boolean case - Purpose: Scalars have no keys
    fn visit_bool<E>(self, _value: bool) -> Result<Walk, E> { Ok(Walk) }

    // Define the signed integer case - Purpose: Scalars have no keys
    fn visit_i64<E>(self, _value: i64) -> Result<Walk, E> { Ok(Walk) }

    // Define the unsigned integer case - Purpose: Scalars have no keys
    fn visit_u64<E>(self, _value: u64) -> Result<Walk, E> { Ok(Walk) }

    // Define the number case - Purpose: Scalars have no keys
    fn visit_f64<E>(self, _value: f64) -> Result<Walk, E> { Ok(Walk) }

    // Define the text case - Purpose: Scalars have no keys
    fn visit_str<E>(self, _value: &str) -> Result<Walk, E> { Ok(Walk) }

    // Define the null case - Purpose: Scalars have no keys
    fn visit_unit<E>(self) -> Result<Walk, E> { Ok(Walk) }

    // Define the list case - Purpose: Objects inside lists are checked by the same rule
    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Walk, A::Error> {
        // Loop block: for each item, walk it - Purpose: Every nested object is reached
        while items.next_element::<Walk>()?.is_some() {}
        // Return the walk - Purpose: The list passed
        Ok(Walk)
    }

    // Define the object case - Purpose: Track the keys of this one object
    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Walk, A::Error> {
        // Create the key set - Purpose: Keys are compared as decoded text, so an escaped spelling equals the plain one
        let mut seen: HashSet<String> = HashSet::new();
        // Loop block: for each key, check it and walk its value - Purpose: Objects inside objects are reached
        while let Some(key) = entries.next_key::<String>()? {
            // Conditional block: if the key was already seen, then refuse - Purpose: serde_json adds the line and the column to this error
            if !seen.insert(key.clone()) { return Err(A::Error::custom(format!("{REPEATED_KEY_MARKER}{}", serde_json::to_string(&key).unwrap_or_default()))); }
            // Walk the value - Purpose: Nested objects have their own key sets
            entries.next_value::<Walk>()?;
        }
        // Return the walk - Purpose: The object passed
        Ok(Walk)
    }
}

// Define a function called strict_json_checking_check_bytes with the bytes of a document - Purpose: Refuse a document in which any object repeats a key, and pass everything else on untouched
pub fn strict_json_checking_check_bytes(bytes: &[u8]) -> Result<(), String> {
    // Create the reader - Purpose: serde_json tracks the line and the column
    let mut reader = serde_json::Deserializer::from_slice(bytes);
    // Walk the document and make sure nothing trails it - Purpose: The first problem found is reported
    let outcome = Walk::deserialize(&mut reader).and_then(|_| reader.end());
    // Conditional block: if the walk found no problem, then the document passes - Purpose: The common case costs one pass
    let Err(error) = outcome else { return Ok(()) };
    // Conditional block: if the problem is not a repeated key, then pass the document on - Purpose: Malformed JSON keeps the original error from the existing parser
    if !error.is_data() || !error.to_string().starts_with(REPEATED_KEY_MARKER) { return Ok(()); }
    // Read the document again for well-formedness only - Purpose: A repeat followed by a syntax error is still malformed, and the original error must win
    let mut second = serde_json::Deserializer::from_slice(bytes);
    // Check the syntax of the whole document - Purpose: Only refuse documents the existing parser would otherwise accept
    if IgnoredAny::deserialize(&mut second).and_then(|_| second.end()).is_err() { return Ok(()); }
    // Return the refusal - Purpose: Names the key, the line and the column and nothing else from the file
    Err(error.to_string())
}

// Define a function called strict_json_checking_check_text with the text of a document - Purpose: The same check for text that is already decoded
pub fn strict_json_checking_check_text(text: &str) -> Result<(), String> {
    // Check the bytes - Purpose: One implementation for both
    strict_json_checking_check_bytes(text.as_bytes())
}
