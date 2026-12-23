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
// Define the structure called ParsedLocation - Purpose: Split a location into a platform, a container and a path
pub struct ParsedLocation {
    // Field holding the platform - Purpose: Choose the adapter
    pub platform: LocationPlatform,
    // Field holding the container - Purpose: The bucket or the blob container, empty for local paths
    pub container: String,
    // Field holding the account - Purpose: The Azure storage account when the address names it, otherwise empty
    pub account: String,
    // Field holding the path - Purpose: The object path inside the container without a trailing slash, or the whole local path
    pub path: String,
    // Field holding the prefix - Purpose: The scheme and authority text so listings can be turned back into full addresses
    pub prefix: String,
}

// Define a function called location_clean_path with the text after the container - Purpose: Reject dotted and empty segments and drop one trailing slash
fn location_clean_path(text: &str, whole: &str) -> Outcome<String> {
    // Drop trailing slashes - Purpose: A folder address with a trailing slash names the same folder
    let trimmed = text.trim_end_matches('/');
    // Conditional block: an empty path is the root of the container - Purpose: Listing the whole container is allowed
    if trimmed.is_empty() { return Ok(String::new()); }
    // Loop block: for each segment, check it - Purpose: Path traversal must never reach the store
    for segment in trimmed.split('/') {
        // Lowercase the segment - Purpose: Encoded dots are spelled with either letter case
        let lower = segment.to_ascii_lowercase();
        // Conditional block: empty or dotted segments are refused - Purpose: Dot segments could climb out of the intended folder
        if segment.is_empty() || segment == "." || segment == ".." || lower == "%2e" || lower == "%2e%2e" || lower == ".%2e" || lower == "%2e." { return Err(error_model_location(&format!("the location {whole} has an empty or dotted path segment, which is refused"))); }
    }
    // Return the cleaned path - Purpose: Hand it to the caller
    Ok(trimmed.to_string())
}

// Define a function called location_parse_cloud with a scheme, a platform and the text - Purpose: Split one cloud address into container, account and path
fn location_parse_cloud(prefix: &str, platform: LocationPlatform, text: &str) -> Outcome<ParsedLocation> {
    // Take the text after the scheme - Purpose: Work on the authority and the path
    let rest = &text[prefix.len()..];
    // Split at the first slash - Purpose: The authority names the container
    let (authority, path_text) = rest.split_once('/').unwrap_or((rest, ""));
    // Create the account variable - Purpose: Only Azure addresses may carry one
    let mut account = String::new();
    // Create the container variable - Purpose: Start from the whole authority
    let mut container = authority.to_string();
    // Conditional block: Azure addresses may read container at account host - Purpose: The documented abfss form
    if platform == LocationPlatform::MicrosoftAzure && authority.contains('@') {
        // Split at the at sign - Purpose: Container then host
        let (name, host) = authority.split_once('@').unwrap_or((authority, ""));
        // Remove the standard host suffix - Purpose: What remains is the account name
        let Some(found) = host.strip_suffix(".dfs.core.windows.net") else { return Err(error_model_location(&format!("the location {text} must name its account as account.dfs.core.windows.net"))); };
        // Conditional block: an account name has no dots and is not empty - Purpose: Refuse odd hosts
        if found.is_empty() || found.contains('.') { return Err(error_model_location(&format!("the location {text} has an invalid account name"))); }
        // Keep the parts - Purpose: Store them in the result
        container = name.to_string();
        // Keep the account - Purpose: Store it in the result
        account = found.to_string();
    }
    // Conditional block: the container must be present and plain - Purpose: Never guess a missing container, never accept user names or ports
    if container.is_empty() || container.contains('@') || container.contains(':') || container.contains('\\') { return Err(error_model_location(&format!("the location {text} has no valid container name"))); }
    // Clean the path - Purpose: Reject traversal
    let path = location_clean_path(path_text, text)?;
    // Build the prefix - Purpose: Listings are turned back into full addresses
    let full_prefix = format!("{}{}", prefix, authority);
    // Return the parsed location - Purpose: Hand it to the caller
    Ok(ParsedLocation { platform, container, account, path, prefix: full_prefix })
}

// Define a function called location_parse with a text - Purpose: Decide which platform a location names
pub fn location_parse(text: &str) -> Outcome<ParsedLocation> {
    // Conditional block: if the text is empty, then fail - Purpose: Never guess
    if text.trim().is_empty() { return Err(error_model_location("a location must not be empty")); }
    // Create the scheme table - Purpose: Four forms from the Portability Commandment
    let schemes = [("gs://", LocationPlatform::GoogleCloud), ("s3://", LocationPlatform::AmazonWebServices), ("abfss://", LocationPlatform::MicrosoftAzure)];
    // Loop block: for each scheme, check the prefix - Purpose: Recognize cloud addresses
    for (prefix, platform) in schemes {
        // Conditional block: if the text starts with the scheme, then split it - Purpose: Return the platform, container and path
        if text.starts_with(prefix) { return location_parse_cloud(prefix, platform, text); }
    }
    // Return a local location - Purpose: Everything else is a local path
    Ok(ParsedLocation { platform: LocationPlatform::Local, container: String::new(), account: String::new(), path: text.to_string(), prefix: String::new() })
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
