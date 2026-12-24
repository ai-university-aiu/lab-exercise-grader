// Import the error helpers - Purpose: Unreadable submissions
use crate::error_model::{error_model_input, Outcome};
// Import the storage trait - Purpose: Read through the one door
use crate::storage_adapter::StorageAdapter;
// Import canonical writing - Purpose: Hash one byte form
use crate::strict_json::strict_json_canonical;
// Import the hash - Purpose: Content hashes
use sha2::{Digest, Sha256};
// Import sorted maps - Purpose: Stable order
use std::collections::BTreeMap;

// Set the entry limit - Purpose: Bounded work
pub const SUBMISSION_MAXIMUM_ENTRIES: usize = 10_000;
// Set the file limit - Purpose: Bounded memory
pub const SUBMISSION_MAXIMUM_FILE_BYTES: usize = 50 * 1024 * 1024;
// Set the total limit - Purpose: Bounded memory
pub const SUBMISSION_MAXIMUM_TOTAL_BYTES: usize = 200 * 1024 * 1024;

// Define the structure called Snapshot - Purpose: The exact bytes that are both hashed and checked
pub struct Snapshot {
    // The files - Purpose: Relative path to bytes
    pub files: BTreeMap<String, Vec<u8>>,
    // The content hash - Purpose: Covers every path and byte
    pub content_hash: String,
}

// Define a function called submission_hexadecimal with bytes - Purpose: Lowercase hexadecimal text
pub fn submission_hexadecimal(bytes: &[u8]) -> String {
    // Format each byte - Purpose: Two digits each
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

// Define a function called submission_sha256 with bytes - Purpose: One hash function for the whole tool
pub fn submission_sha256(bytes: &[u8]) -> String {
    // Hash and format - Purpose: Text form
    submission_hexadecimal(&Sha256::digest(bytes))
}

// Define a function called submission_snapshot with storage and a location - Purpose: Read every file once
pub fn submission_snapshot(storage: &dyn StorageAdapter, location: &str) -> Outcome<Snapshot> {
    // List the files - Purpose: Links and excess entries are refused there
    let entries = storage.storage_adapter_list(location, SUBMISSION_MAXIMUM_ENTRIES)?;
    // Conditional block: an empty submission is unreadable - Purpose: Nothing to grade
    if entries.is_empty() { return Err(error_model_input(format!("there are no files at {location}"))); }
    // Start the files - Purpose: Collect them
    let mut files = BTreeMap::new();
    // Count the bytes - Purpose: Enforce the total
    let mut total = 0usize;
    // Loop block: read each file - Purpose: Keep its bytes
    for entry in entries {
        // Read within the limit - Purpose: Bounded
        let bytes = storage.storage_adapter_read(&entry.location, SUBMISSION_MAXIMUM_FILE_BYTES)?;
        // Add its size - Purpose: Running total
        total += bytes.len();
        // Conditional block: refuse an oversized submission - Purpose: Bounded memory
        if total > SUBMISSION_MAXIMUM_TOTAL_BYTES { return Err(error_model_input(format!("{location} holds more than {SUBMISSION_MAXIMUM_TOTAL_BYTES} bytes"))); }
        // Keep the file - Purpose: By relative path
        files.insert(entry.relative, bytes);
    }
    // Build the manifest - Purpose: Pairs of path and file hash in sorted order
    let manifest = serde_json::json!(files.iter().map(|(path, bytes)| (path, submission_sha256(bytes))).collect::<Vec<_>>());
    // Hash the manifest - Purpose: One hash for the folder
    let content_hash = submission_sha256(&strict_json_canonical(&manifest));
    // Return the snapshot - Purpose: Done
    Ok(Snapshot { files, content_hash })
}
