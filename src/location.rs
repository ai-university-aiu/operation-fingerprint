// Import the error helpers - Purpose: Report unusable locations
use crate::error_model::{error_model_location, Outcome};

// Derive the usual traits for a platform - Purpose: Allow comparing and printing
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// Define the enumeration called LocationPlatform - Purpose: Name every place a file can live
pub enum LocationPlatform {
    // Variant for plain local paths - Purpose: The open source software path
    Local,
    // Variant for gs:// addresses - Purpose: Google Cloud Storage
    GoogleCloud,
    // Variant for s3:// addresses - Purpose: Amazon Simple Storage Service
    AmazonWebServices,
    // Variant for abfss:// addresses - Purpose: Azure Blob Storage
    MicrosoftAzure,
}

// Derive the usual traits for a parsed location - Purpose: Allow comparing and printing
#[derive(Clone, Debug, PartialEq, Eq)]
// Define the structure called ParsedLocation - Purpose: Split a location into a platform and a path
pub struct ParsedLocation {
    // Field holding the platform - Purpose: Choose the adapter
    pub platform: LocationPlatform,
    // Field holding the path - Purpose: Everything after the scheme
    pub path: String,
}

// Define a function called location_parse with a text - Purpose: Decide which platform a location names
pub fn location_parse(text: &str) -> Outcome<ParsedLocation> {
    // Conditional block: if the text is empty, then fail - Purpose: Never guess
    if text.trim().is_empty() { return Err(error_model_location("a location must not be empty")); }
    // Create the scheme table - Purpose: Four forms from the Portability Commandment
    let schemes = [("gs://", LocationPlatform::GoogleCloud), ("s3://", LocationPlatform::AmazonWebServices), ("abfss://", LocationPlatform::MicrosoftAzure)];
    // Loop block: for each scheme, check the prefix - Purpose: Recognize cloud addresses
    for (prefix, platform) in schemes {
        // Conditional block: if the text starts with the scheme, then split it - Purpose: Return the platform and the rest
        if let Some(rest) = text.strip_prefix(prefix) { return Ok(ParsedLocation { platform, path: rest.to_string() }); }
    }
    // Return a local location - Purpose: Everything else is a local path
    Ok(ParsedLocation { platform: LocationPlatform::Local, path: text.to_string() })
}

// Define a function called location_glob_match with a pattern and a text - Purpose: Match text against a pattern where star means any characters
pub fn location_glob_match(pattern: &str, text: &str) -> bool {
    // Split the pattern at stars - Purpose: The pieces must appear in order
    let pieces: Vec<&str> = pattern.split('*').collect();
    // Conditional block: with no star, the text must equal the pattern - Purpose: Plain comparison
    if pieces.len() == 1 { return pattern == text; }
    // Check the start - Purpose: Text begins with the first piece
    let Some(mut rest) = text.strip_prefix(pieces[0]) else { return false };
    // Loop block: for each middle piece, find it in the rest - Purpose: Pieces appear in order
    for piece in &pieces[1..pieces.len() - 1] {
        // Find the piece - Purpose: Move past it
        match rest.find(piece) { Some(position) => rest = &rest[position + piece.len()..], None => return false }
    }
    // Check the end - Purpose: Text ends with the last piece
    rest.ends_with(pieces[pieces.len() - 1])
}

// Define a function called location_is_ignored with a relative path and the ignore patterns - Purpose: Decide whether a scan skips a path
pub fn location_is_ignored(relative_path: &str, patterns: &[String]) -> bool {
    // Return true when any pattern matches the whole path or one component - Purpose: Folder names such as target and file globs such as star dot min dot py
    patterns.iter().any(|pattern| location_glob_match(pattern, relative_path) || relative_path.split('/').any(|component| location_glob_match(pattern, component)))
}
