// Import the command line - Purpose: The program entry
use conversion_equivalence_gate::command_line::command_line_execute;
// Import the local adapter - Purpose: Used by the default build
#[cfg(not(feature = "cloud_storage"))]
// Import it - Purpose: Local files only
use conversion_equivalence_gate::storage_adapter::LocalStorage;

// Define a function called main_execute with the arguments - Purpose: Pick the storage and run
fn main_execute(arguments: &[String]) -> i32 {
    // Build the cloud adapter when compiled in - Purpose: It also serves local paths
    #[cfg(feature = "cloud_storage")]
    // Create it - Purpose: A setup failure is exit code three
    let storage = match conversion_equivalence_gate::cloud_storage::CloudStorage::cloud_storage_new(Box::new(conversion_equivalence_gate::cloud_storage::EnvironmentStores)) { Ok(storage) => storage, Err(error) => { eprintln!("error: {}", error.message); return 3; } };
    // Use the local adapter otherwise - Purpose: No network code
    #[cfg(not(feature = "cloud_storage"))]
    // Create it - Purpose: Local files only
    let storage = LocalStorage;
    // Run the command - Purpose: Real streams
    command_line_execute(arguments, &storage, &mut std::io::stdout(), &mut std::io::stderr())
}

// Define a function called main with no inputs - Purpose: Exit with the documented code, four for any internal fault
fn main() {
    // Collect the arguments - Purpose: Odd bytes are replaced and then fail as names
    let arguments: Vec<String> = std::env::args_os().map(|argument| argument.to_string_lossy().into_owned()).collect();
    // Run and catch a crash - Purpose: A panic must give exit code four
    let code = std::panic::catch_unwind(|| main_execute(&arguments)).unwrap_or(4);
    // Leave with the code - Purpose: The build reads it
    std::process::exit(code);
}
