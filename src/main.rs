// Import the program entry - Purpose: Run one command
use lab_exercise_grader::command_line::command_line_execute;
// Import writing - Purpose: A closed pipe must not crash
use std::io::Write;

// Define a function called main - Purpose: Connect the library to the process
fn main() {
    // Read the arguments without panicking on bad text - Purpose: Replace unreadable characters
    let arguments: Vec<String> = std::env::args_os().skip(1).map(|argument| argument.to_string_lossy().into_owned()).collect();
    // Run, catching any internal fault - Purpose: Exit code four instead of a crash code
    let code = std::panic::catch_unwind(|| {
        // Choose the storage - Purpose: Cloud addresses need the feature
        #[cfg(feature = "cloud_storage")]
        // Use the cloud aware storage - Purpose: Local paths still work
        let storage = lab_exercise_grader::cloud_storage::CloudStorage::cloud_storage_from_environment();
        // Choose the storage without the feature - Purpose: Local only
        #[cfg(not(feature = "cloud_storage"))]
        // Use local storage - Purpose: The default build
        let storage = lab_exercise_grader::storage_adapter::LocalStorage;
        // Execute - Purpose: One command
        let answer = command_line_execute(&arguments, &storage);
        // Print the report - Purpose: Ignore a closed pipe
        let _ = std::io::stdout().write_all(answer.output.as_bytes());
        // Print any error - Purpose: Ignore a closed pipe
        let _ = std::io::stderr().write_all(answer.error.as_bytes());
        // Hand back the code - Purpose: For the process
        answer.exit_code
    });
    // Leave - Purpose: Four means internal error
    std::process::exit(code.unwrap_or(4));
}
