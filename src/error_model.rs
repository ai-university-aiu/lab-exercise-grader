// Define the error kinds - Purpose: Each kind has its own exit code
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the enumeration called ErrorKind - Purpose: Name the three ways a run can stop
pub enum ErrorKind {
    // A bad rubric, key, result file or setting - Purpose: Exit code two
    Configuration,
    // A file that cannot be read or written - Purpose: Exit code three
    Input,
    // A fault inside the program - Purpose: Exit code four
    Internal,
}

// Derive debug printing - Purpose: Tests print failures
#[derive(Debug)]
// Define the structure called Failure - Purpose: Carry a kind and a plain message
pub struct Failure {
    // The kind - Purpose: Chooses the exit code
    pub kind: ErrorKind,
    // The message - Purpose: Tells the user what to fix
    pub message: String,
}

// Define the result type - Purpose: Shorten every signature
pub type Outcome<T> = Result<T, Failure>;

// Define a function called error_model_configuration with a message - Purpose: Build a configuration error
pub fn error_model_configuration(message: impl Into<String>) -> Failure {
    // Return the failure - Purpose: Mark it as configuration
    Failure { kind: ErrorKind::Configuration, message: message.into() }
}

// Define a function called error_model_input with a message - Purpose: Build an unreadable input error
pub fn error_model_input(message: impl Into<String>) -> Failure {
    // Return the failure - Purpose: Mark it as input
    Failure { kind: ErrorKind::Input, message: message.into() }
}

// Define a function called error_model_exit_code with a kind - Purpose: Map kinds to the documented codes
pub fn error_model_exit_code(kind: ErrorKind) -> i32 {
    // Choose by kind - Purpose: Two, three or four
    match kind {
        // Configuration is two - Purpose: Documented contract
        ErrorKind::Configuration => 2,
        // Input is three - Purpose: Documented contract
        ErrorKind::Input => 3,
        // Internal is four - Purpose: Documented contract
        ErrorKind::Internal => 4,
    }
}

// Define a function called error_model_name with a kind - Purpose: Name the kind in the error response
pub fn error_model_name(kind: ErrorKind) -> &'static str {
    // Choose by kind - Purpose: Stable words
    match kind {
        // Configuration - Purpose: Stable word
        ErrorKind::Configuration => "configuration_error",
        // Input - Purpose: Stable word
        ErrorKind::Input => "unreadable_input",
        // Internal - Purpose: Stable word
        ErrorKind::Internal => "internal_error",
    }
}
