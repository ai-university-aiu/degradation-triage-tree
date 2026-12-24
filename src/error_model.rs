// Import JSON values - Purpose: Errors are written as documents
use serde_json::{Value, json};

// Derive the usual traits - Purpose: Tests compare and print kinds
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the kinds of failure - Purpose: One kind for each non-zero exit code
pub enum ErrorKind { Finding, Configuration, Unreadable, Internal }

// Derive the usual traits - Purpose: Tests print errors
#[derive(Debug, Clone)]
// Define the structure of one error - Purpose: Kind, message and details
pub struct TriageError { pub kind: ErrorKind, pub message: String, pub details: Value }

// Define the result type - Purpose: Every fallible step returns this
pub type Outcome<T> = Result<T, TriageError>;

// Define a function called error_model_new with a kind and a message - Purpose: One place that builds errors
fn error_model_new(kind: ErrorKind, message: &str) -> TriageError { TriageError { kind, message: message.to_string(), details: json!([]) } }

// Define a function called error_model_finding - Purpose: A failed gate, exit code one
pub fn error_model_finding(message: &str) -> TriageError { error_model_new(ErrorKind::Finding, message) }

// Define a function called error_model_configuration - Purpose: A configuration or schema error, exit code two
pub fn error_model_configuration(message: &str) -> TriageError { error_model_new(ErrorKind::Configuration, message) }

// Define a function called error_model_unreadable - Purpose: An unreadable or unwritable location, exit code three
pub fn error_model_unreadable(message: &str) -> TriageError { error_model_new(ErrorKind::Unreadable, message) }

// Define a function called error_model_internal - Purpose: A defect in the program, exit code four
pub fn error_model_internal(message: &str) -> TriageError { error_model_new(ErrorKind::Internal, message) }

// Define a function called error_model_exit_code with a kind - Purpose: The fixed mapping of the command-line contract
pub fn error_model_exit_code(kind: ErrorKind) -> i32 {
    // Conditional block: choose by kind - Purpose: One code each
    match kind { ErrorKind::Finding => 1, ErrorKind::Configuration => 2, ErrorKind::Unreadable => 3, ErrorKind::Internal => 4 }
}

// Define a function called error_model_document with an error - Purpose: The published error document
pub fn error_model_document(error: &TriageError) -> Value {
    // Name the kind - Purpose: The published code
    let code = match error.kind { ErrorKind::Finding => "finding_error", ErrorKind::Configuration => "configuration_or_schema_error", ErrorKind::Unreadable => "unreadable_location_error", ErrorKind::Internal => "internal_error" };
    // Return the document - Purpose: Code, message and details
    json!({"schema_version": "1", "error_code": code, "message": error.message, "details": error.details})
}
