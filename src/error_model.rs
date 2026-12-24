// Derive comparing and printing - Purpose: Tests compare kinds
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// Define the enumeration called ErrorKind - Purpose: One kind per failing exit code
pub enum ErrorKind {
    // Variant for bad configuration or schema - Purpose: Exit code two
    Configuration,
    // Variant for unreadable or unwritable places - Purpose: Exit code three
    Location,
    // Variant for faults inside the program - Purpose: Exit code four
    Internal,
}

// Derive comparing and printing - Purpose: Tests inspect errors
#[derive(Clone, Debug, PartialEq, Eq)]
// Define the structure called GateError - Purpose: A kind with a plain message
pub struct GateError {
    // Field holding the kind - Purpose: Chooses the exit code
    pub kind: ErrorKind,
    // Field holding the message - Purpose: Tells the person what to fix
    pub message: String,
}

// Name the result type called Outcome - Purpose: Keep signatures short
pub type Outcome<T> = Result<T, GateError>;

// Define a function called error_model_configuration with a message - Purpose: Build a configuration error
pub fn error_model_configuration(message: impl Into<String>) -> GateError {
    // Return the error - Purpose: Exit code two
    GateError { kind: ErrorKind::Configuration, message: message.into() }
}

// Define a function called error_model_location with a message - Purpose: Build a location error
pub fn error_model_location(message: impl Into<String>) -> GateError {
    // Return the error - Purpose: Exit code three
    GateError { kind: ErrorKind::Location, message: message.into() }
}

// Define a function called error_model_exit_code with a kind - Purpose: Map each kind to its documented exit code
pub fn error_model_exit_code(kind: ErrorKind) -> i32 {
    // Match the kind - Purpose: Two, three or four
    match kind {
        // Arm for configuration - Purpose: Exit code two
        ErrorKind::Configuration => 2,
        // Arm for location - Purpose: Exit code three
        ErrorKind::Location => 3,
        // Arm for internal faults - Purpose: Exit code four
        ErrorKind::Internal => 4,
    }
}

// Define a function called error_model_kind_name with a kind - Purpose: Name the kind in the error response
pub fn error_model_kind_name(kind: ErrorKind) -> &'static str {
    // Match the kind - Purpose: Fixed words that the schema lists
    match kind {
        // Arm for configuration - Purpose: Name it
        ErrorKind::Configuration => "configuration",
        // Arm for location - Purpose: Name it
        ErrorKind::Location => "location",
        // Arm for internal faults - Purpose: Name it
        ErrorKind::Internal => "internal",
    }
}
