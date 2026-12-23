// Derive the usual traits for a wire value - Purpose: Allow cloning and comparing in tests
#[derive(Clone, Debug, PartialEq)]
// Define the enumeration called WireValue - Purpose: Hold the four protocol buffer wire types without needing any generated code
pub enum WireValue {
    // Variant for variable-length integers - Purpose: Integers and booleans
    Varint(u64),
    // Variant for eight-byte values - Purpose: Doubles and fixed integers
    Fixed64(u64),
    // Variant for length-delimited bytes - Purpose: Strings, bytes and nested messages
    Bytes(Vec<u8>),
    // Variant for four-byte values - Purpose: Floats and fixed integers
    Fixed32(u32),
}

// Derive the usual traits for a field - Purpose: Allow cloning and comparing in tests
#[derive(Clone, Debug, PartialEq)]
// Define the structure called WireField - Purpose: Pair a field number with its value
pub struct WireField {
    // Field holding the number - Purpose: Identify the field in its message
    pub number: u32,
    // Field holding the value - Purpose: The decoded content
    pub value: WireValue,
}

// Define a function called protobuf_reader_read_varint with bytes and a position - Purpose: Decode one variable-length integer
fn protobuf_reader_read_varint(bytes: &[u8], position: &mut usize) -> Option<u64> {
    // Create the result and the shift - Purpose: Accumulate seven bits at a time
    let (mut result, mut shift) = (0u64, 0u32);
    // Loop block: read bytes until one has no continuation bit - Purpose: Variable length
    loop {
        // Read the next byte - Purpose: Fail on truncated input
        let byte = *bytes.get(*position)?;
        // Advance - Purpose: Move past the byte
        *position += 1;
        // Add its low seven bits - Purpose: Build the number
        result |= ((byte & 0x7f) as u64).checked_shl(shift)?;
        // Conditional block: if the continuation bit is clear, then finish - Purpose: End of the number
        if byte & 0x80 == 0 { return Some(result); }
        // Advance the shift - Purpose: Next seven bits
        shift += 7;
        // Conditional block: a varint longer than ten bytes is malformed - Purpose: Reject hostile input
        if shift > 63 { return None; }
    }
}

// Define a function called protobuf_reader_parse with bytes - Purpose: Split one message into its fields, or fail on malformed input
pub fn protobuf_reader_parse(bytes: &[u8]) -> Option<Vec<WireField>> {
    // Create the result and the position - Purpose: Walk the bytes once
    let (mut fields, mut position) = (Vec::new(), 0usize);
    // Loop block: while bytes remain, read one field - Purpose: Fields follow each other
    while position < bytes.len() {
        // Read the key - Purpose: It holds the field number and wire type
        let key = protobuf_reader_read_varint(bytes, &mut position)?;
        // Split the key - Purpose: Number above, wire type in the low three bits
        let (number, wire_type) = ((key >> 3) as u32, key & 7);
        // Read the value by wire type - Purpose: Four types are supported
        let value = match wire_type {
            // Arm for varints - Purpose: Integers
            0 => WireValue::Varint(protobuf_reader_read_varint(bytes, &mut position)?),
            // Arm for fixed eight bytes - Purpose: Doubles
            1 => { let chunk = bytes.get(position..position + 8)?; position += 8; WireValue::Fixed64(u64::from_le_bytes(chunk.try_into().ok()?)) }
            // Arm for length-delimited - Purpose: Strings and messages
            2 => { let length = protobuf_reader_read_varint(bytes, &mut position)? as usize; let chunk = bytes.get(position..position.checked_add(length)?)?; position += length; WireValue::Bytes(chunk.to_vec()) }
            // Arm for fixed four bytes - Purpose: Floats
            5 => { let chunk = bytes.get(position..position + 4)?; position += 4; WireValue::Fixed32(u32::from_le_bytes(chunk.try_into().ok()?)) }
            // Arm for anything else - Purpose: Groups and unknown types are malformed here
            _ => return None,
        };
        // Add the field - Purpose: Keep order
        fields.push(WireField { number, value });
    }
    // Return the fields - Purpose: Hand them to the caller
    Some(fields)
}

// Define a function called protobuf_reader_text with a field value - Purpose: Read bytes as text
pub fn protobuf_reader_text(value: &WireValue) -> Option<String> {
    // Return the text of a bytes value - Purpose: Strings are bytes on the wire
    if let WireValue::Bytes(bytes) = value { String::from_utf8(bytes.clone()).ok() } else { None }
}

// Define a function called protobuf_reader_find with fields and a number - Purpose: Collect every value of one field number in order
pub fn protobuf_reader_find(fields: &[WireField], number: u32) -> Vec<&WireValue> {
    // Return the matching values - Purpose: Repeated fields appear several times
    fields.iter().filter(|field| field.number == number).map(|field| &field.value).collect()
}
