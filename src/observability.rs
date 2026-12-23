// Import the writing trait - Purpose: Logs go to a replaceable error stream
use std::io::Write;

// Derive the usual traits for counters - Purpose: Allow copying and printing
#[derive(Clone, Debug, Default, PartialEq, Eq)]
// Define the structure called Counters - Purpose: Count what a run did
pub struct Counters {
    // Field holding the file count - Purpose: files_scanned
    pub files_scanned: usize,
    // Field holding the operation count - Purpose: operations_fingerprinted
    pub operations_fingerprinted: usize,
    // Field holding the warning count - Purpose: warnings_emitted
    pub warnings_emitted: usize,
    // Field holding the finding count - Purpose: findings_reported
    pub findings_reported: usize,
}

// Define a function called observability_level_rank with a level name - Purpose: Order levels so they can be compared
pub fn observability_level_rank(level: &str) -> Option<u8> {
    // Return the rank - Purpose: error is the quietest, debug the loudest
    match level { "error" => Some(0), "warning" => Some(1), "information" => Some(2), "debug" => Some(3), _ => None }
}

// Define a function called observability_log with a stream, a configured level, a message level, a module and a message - Purpose: Write one JSON log line when the level is enabled
pub fn observability_log(stream: &mut dyn Write, configured: &str, level: &str, module: &str, message: &str) {
    // Conditional block: skip messages quieter than the configured level - Purpose: Respect --log_level
    if observability_level_rank(level) > observability_level_rank(configured) { return; }
    // Read the time - Purpose: Logs carry a time, unlike the documents, which never do
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|elapsed| elapsed.as_secs()).unwrap_or(0);
    // Write the line - Purpose: One JSON object per line
    let _ = writeln!(stream, "{}", serde_json::json!({"level": level, "time": seconds, "module": module, "message": message}));
}

// Define a function called observability_summary with a stream, a level, counters, duration and exit code - Purpose: End every run with one summary line
pub fn observability_summary(stream: &mut dyn Write, configured: &str, counters: &Counters, duration_milliseconds: u128, exit_code: i32) {
    // Build the message - Purpose: Counts and the exit code
    let message = format!("files_scanned={} operations_fingerprinted={} warnings_emitted={} findings_reported={} run_duration_milliseconds={} exit_code={}", counters.files_scanned, counters.operations_fingerprinted, counters.warnings_emitted, counters.findings_reported, duration_milliseconds, exit_code);
    // Log it at information level - Purpose: Every run ends with one line
    observability_log(stream, configured, "information", "observability", &message);
}
