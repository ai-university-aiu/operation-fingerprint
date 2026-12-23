// Import the serde_json value type - Purpose: Build the error response document as plain data
use serde_json::{json, Value};
// Import the formatting traits - Purpose: Let errors print as short messages
use std::fmt;

// Declare the kinds of error the tool can raise - Purpose: Map each kind to exactly one exit code and web status
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// Define the enumeration called ErrorKind - Purpose: Keep the error vocabulary closed and checkable
pub enum ErrorKind {
    // Variant for bad settings or alias tables - Purpose: Report problems the user can fix in configuration
    ConfigurationError,
    // Variant for documents that break a schema - Purpose: Report problems in the shape of a document
    SchemaError,
    // Variant for unreadable input content - Purpose: Report input that cannot be read as text or data
    InputError,
    // Variant for unreachable locations - Purpose: Report locations that cannot be opened
    LocationError,
    // Variant for bugs inside the tool - Purpose: Separate the tool's own faults from user faults
    InternalError,
}

// Derive cloning and debugging for the error - Purpose: Let errors be copied into reports and printed in tests
#[derive(Clone, Debug)]
// Define the error structure called OperationFingerprintError - Purpose: Carry a kind, a short message, and details through every layer
pub struct OperationFingerprintError {
    // Field holding the kind - Purpose: Decide the exit code
    pub kind: ErrorKind,
    // Field holding the message - Purpose: Give the user one plain sentence
    pub message: String,
    // Field holding the details - Purpose: Give extra context without a stack trace
    pub details: String,
}

// Define the result alias called Outcome - Purpose: Shorten every fallible signature in the crate
pub type Outcome<T> = Result<T, OperationFingerprintError>;

// Define a function called error_model_new with a kind, a message and details - Purpose: Build one error value in one place
pub fn error_model_new(kind: ErrorKind, message: &str, details: &str) -> OperationFingerprintError {
    // Return the error built from the three parts - Purpose: Hand the caller a ready error
    OperationFingerprintError { kind, message: message.to_string(), details: details.to_string() }
}

// Define a function called error_model_configuration with a message - Purpose: Shorten the creation of configuration errors
pub fn error_model_configuration(message: &str) -> OperationFingerprintError {
    // Return a configuration error with no details - Purpose: Keep the call sites short
    error_model_new(ErrorKind::ConfigurationError, message, "")
}

// Define a function called error_model_schema with a message - Purpose: Shorten the creation of schema errors
pub fn error_model_schema(message: &str) -> OperationFingerprintError {
    // Return a schema error with no details - Purpose: Keep the call sites short
    error_model_new(ErrorKind::SchemaError, message, "")
}

// Define a function called error_model_input with a message - Purpose: Shorten the creation of input errors
pub fn error_model_input(message: &str) -> OperationFingerprintError {
    // Return an input error with no details - Purpose: Keep the call sites short
    error_model_new(ErrorKind::InputError, message, "")
}

// Define a function called error_model_location with a message - Purpose: Shorten the creation of location errors
pub fn error_model_location(message: &str) -> OperationFingerprintError {
    // Return a location error with no details - Purpose: Keep the call sites short
    error_model_new(ErrorKind::LocationError, message, "")
}

// Define a function called error_model_internal with a message - Purpose: Shorten the creation of internal errors
pub fn error_model_internal(message: &str) -> OperationFingerprintError {
    // Return an internal error with no details - Purpose: Keep the call sites short
    error_model_new(ErrorKind::InternalError, message, "")
}

// Define a function called error_model_exit_code with a kind - Purpose: Hold the only mapping from errors to exit codes
pub fn error_model_exit_code(kind: ErrorKind) -> i32 {
    // Conditional block: choose the code by kind - Purpose: Follow the exit code table of the Specification
    match kind {
        // Arm for configuration and schema problems - Purpose: These are exit code two
        ErrorKind::ConfigurationError | ErrorKind::SchemaError => 2,
        // Arm for input and location problems - Purpose: These are exit code three
        ErrorKind::InputError | ErrorKind::LocationError => 3,
        // Arm for internal problems - Purpose: These are exit code four
        ErrorKind::InternalError => 4,
    }
}

// Define a function called error_model_web_status with a kind - Purpose: Hold the only mapping from errors to web statuses
pub fn error_model_web_status(kind: ErrorKind) -> u16 {
    // Conditional block: choose the status by kind - Purpose: Let the web service reuse the same error vocabulary
    match kind {
        // Arm for client mistakes - Purpose: Two maps to a client error
        ErrorKind::ConfigurationError | ErrorKind::SchemaError => 400,
        // Arm for unreachable inputs - Purpose: Three maps to not found
        ErrorKind::InputError | ErrorKind::LocationError => 404,
        // Arm for internal faults - Purpose: Four maps to a server error
        ErrorKind::InternalError => 500,
    }
}

// Define a function called error_model_error_code with a kind - Purpose: Give every kind a stable machine-readable name
pub fn error_model_error_code(kind: ErrorKind) -> &'static str {
    // Conditional block: choose the name by kind - Purpose: Keep the names in one place
    match kind {
        // Arm for configuration errors - Purpose: Name it
        ErrorKind::ConfigurationError => "configuration_error",
        // Arm for schema errors - Purpose: Name it
        ErrorKind::SchemaError => "schema_error",
        // Arm for input errors - Purpose: Name it
        ErrorKind::InputError => "input_error",
        // Arm for location errors - Purpose: Name it
        ErrorKind::LocationError => "location_error",
        // Arm for internal errors - Purpose: Name it
        ErrorKind::InternalError => "internal_error",
    }
}

// Define a function called error_model_build_response with an error - Purpose: Produce the error_response document of the Specification
pub fn error_model_build_response(error: &OperationFingerprintError) -> Value {
    // Return the document as plain data - Purpose: Let callers print or serve it unchanged
    json!({"error_code": error_model_error_code(error.kind), "message": error.message, "details": error.details})
}

// Implement display for the error - Purpose: Print only the short message and never a stack trace
impl fmt::Display for OperationFingerprintError {
    // Define the format function - Purpose: Satisfy the Display trait
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        // Conditional block: if there are details, then show them after the message - Purpose: Keep the message short but helpful
        if self.details.is_empty() {
            // Write only the message - Purpose: Keep the output to one short line
            write!(formatter, "{}", self.message)
        // Conditional block: otherwise show both parts - Purpose: Give context when it exists
        } else {
            // Write the message and the details - Purpose: Help the user find the cause
            write!(formatter, "{} ({})", self.message, self.details)
        }
    }
}

// Implement the standard error trait - Purpose: Let the error travel through standard error handling
impl std::error::Error for OperationFingerprintError {}
