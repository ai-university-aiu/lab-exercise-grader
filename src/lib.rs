// Declare the error module - Purpose: One place for error kinds and exit codes
pub mod error_model;
// Declare the strict JSON module - Purpose: Refuse repeated keys and write one canonical form
pub mod strict_json;
// Declare the storage module - Purpose: The only door to stored files
pub mod storage_adapter;
// Compile the cloud module only on request - Purpose: The default build is local only
#[cfg(feature = "cloud_storage")]
// Declare the cloud storage module - Purpose: Reach the three clouds
pub mod cloud_storage;
// Declare the rubric module - Purpose: The rubric format
pub mod rubric;
// Declare the submission module - Purpose: Snapshot and content hash
pub mod submission;
// Declare the grading module - Purpose: Evaluate the checks
pub mod grading;
// Declare the signing module - Purpose: Keys and signatures
pub mod signing;
// Declare the command line module - Purpose: The three commands
pub mod command_line;
