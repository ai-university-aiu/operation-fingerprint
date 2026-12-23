// Define a function called normalization_parse_number with a raw literal - Purpose: Read the many spellings of a number
fn normalization_parse_number(raw: &str) -> Option<f64> {
    // Remove digit separators and spaces - Purpose: Treat 1_000 and 1000 alike
    let cleaned: String = raw.trim().replace('_', "");
    // Create a lowercase copy without sign - Purpose: Detect base prefixes
    let lowered = cleaned.trim_start_matches(['-', '+']).to_lowercase();
    // Create a sign multiplier - Purpose: Apply a leading minus once
    let sign = if cleaned.starts_with('-') { -1.0 } else { 1.0 };
    // Conditional block: if the text is hexadecimal, then parse base sixteen - Purpose: Support 0x literals
    if let Some(digits) = lowered.strip_prefix("0x") {
        // Return the parsed value - Purpose: Convert to a number
        return i64::from_str_radix(digits, 16).ok().map(|number| sign * number as f64);
    }
    // Conditional block: if the text is binary, then parse base two - Purpose: Support 0b literals
    if let Some(digits) = lowered.strip_prefix("0b") {
        // Return the parsed value - Purpose: Convert to a number
        return i64::from_str_radix(digits, 2).ok().map(|number| sign * number as f64);
    }
    // Conditional block: if the text is octal, then parse base eight - Purpose: Support 0o literals
    if let Some(digits) = lowered.strip_prefix("0o") {
        // Return the parsed value - Purpose: Convert to a number
        return i64::from_str_radix(digits, 8).ok().map(|number| sign * number as f64);
    }
    // Parse as a decimal floating point number - Purpose: Cover 1e-7, 0.0000001 and 1.0e-07 alike
    cleaned.parse::<f64>().ok().filter(|number| number.is_finite())
}

// Define a function called normalization_format_number with a number - Purpose: Write the shortest text that reads back exactly
pub fn normalization_format_number(number: f64) -> String {
    // Conditional block: if the number is zero, then return zero - Purpose: Merge 0, 0.0 and negative zero
    if number == 0.0 {
        // Return the text - Purpose: One canonical zero
        return "0".to_string();
    }
    // Write the shortest scientific form - Purpose: Let the standard library find the shortest digits
    let scientific = format!("{number:e}");
    // Split into mantissa and exponent - Purpose: Work with digits and exponent separately
    let (mantissa, exponent_text) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    // Parse the exponent - Purpose: Decide plain or scientific form
    let exponent: i32 = exponent_text.parse().unwrap_or(0);
    // Take the sign - Purpose: Re-attach it at the end
    let sign = if mantissa.starts_with('-') { "-" } else { "" };
    // Collect the digits without sign and point - Purpose: Rebuild the text from digits
    let digits: String = mantissa.chars().filter(|character| character.is_ascii_digit()).collect();
    // Conditional block: if the exponent is below negative four or above fifteen, then use scientific form - Purpose: Follow the rule of the Pseudocode
    if !(-4..=15).contains(&exponent) {
        // Create the mantissa text - Purpose: One digit, then a point and the rest when present
        let head = if digits.len() > 1 { format!("{}.{}", &digits[..1], &digits[1..]) } else { digits.clone() };
        // Return the scientific text - Purpose: Short and exact
        return format!("{sign}{head}e{exponent}");
    }
    // Conditional block: if the exponent is negative, then write a leading fraction - Purpose: Show small numbers in plain decimal
    if exponent < 0 {
        // Return zero point, zeros, then digits - Purpose: Plain decimal text
        return format!("{sign}0.{}{digits}", "0".repeat((-exponent - 1) as usize));
    }
    // Compute the count of integer digits - Purpose: Know where the point goes
    let integer_count = exponent as usize + 1;
    // Conditional block: if the digits are no longer than the integer part, then pad with zeros - Purpose: Write whole numbers without a point
    if digits.len() <= integer_count {
        // Return the padded whole number - Purpose: Plain integer text
        return format!("{sign}{digits}{}", "0".repeat(integer_count - digits.len()));
    }
    // Return the number with a point inside - Purpose: Plain decimal text
    format!("{sign}{}.{}", &digits[..integer_count], &digits[integer_count..])
}

// Define a function called normalization_normalize_number_text with a raw literal - Purpose: Give equal numbers written differently one text
pub fn normalization_normalize_number_text(raw: &str) -> String {
    // Conditional block: if the text parses as a number, then format it canonically - Purpose: Apply the number rule
    if let Some(number) = normalization_parse_number(raw) {
        // Return the canonical text - Purpose: One text per number
        return normalization_format_number(number);
    }
    // Return the trimmed raw text - Purpose: Never lose information that is not a number
    raw.trim().to_string()
}

// Define a function called normalization_normalize_constant with a kind and a raw value - Purpose: Canonicalize one constant of any kind
pub fn normalization_normalize_constant(kind: &str, raw: &str) -> String {
    // Conditional block: numbers get the number rule - Purpose: Equal numbers share one text
    if kind == "number" {
        // Return the canonical number text - Purpose: Apply the rule
        return normalization_normalize_number_text(raw);
    }
    // Conditional block: strings are trimmed, and option-like words are lowercased - Purpose: Treat Bilinear and bilinear alike
    if kind == "string" {
        // Trim the text - Purpose: Ignore stray whitespace
        let trimmed = raw.trim();
        // Decide if it looks like an option name - Purpose: Only lowercase short identifier-like words
        let option_like = !trimmed.is_empty() && trimmed.len() <= 32 && trimmed.chars().all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-');
        // Return the normalized text - Purpose: Lowercase option names only
        return if option_like { trimmed.to_lowercase() } else { trimmed.to_string() };
    }
    // Return other constants unchanged - Purpose: Booleans and none are already canonical
    raw.to_string()
}
