// Import the error helpers - Purpose: Report unreadable locations
use crate::error_model::{error_model_input, Outcome};
// Import reading and writing - Purpose: Bounded reads and atomic writes
use std::io::{Read, Write};
// Import path types - Purpose: Containment rules
use std::path::{Path, PathBuf};

// Define the structure called Entry - Purpose: One file found under a location
pub struct Entry {
    // The path relative to the listed root - Purpose: Rubric paths are relative
    pub relative: String,
    // The full location - Purpose: Used to read the file
    pub location: String,
}

// Define the trait called StorageAdapter - Purpose: The only door through which the core touches stored files
pub trait StorageAdapter {
    // Declare listing - Purpose: Find the files of a submission, refusing links and too many entries
    fn storage_adapter_list(&self, root: &str, maximum_entries: usize) -> Outcome<Vec<Entry>>;
    // Declare reading with a limit - Purpose: Never hold more than the limit
    fn storage_adapter_read(&self, location: &str, limit: usize) -> Outcome<Vec<u8>>;
    // Declare writing - Purpose: Store the result file
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Outcome<()>;
    // Declare containment - Purpose: Keep keys and output out of the graded folders
    fn storage_adapter_lies_inside(&self, inner: &str, outer: &str) -> bool;
}

// Define the structure called LocalStorage - Purpose: The always built local filesystem implementation
pub struct LocalStorage;

// Define a function called storage_adapter_refuse_cloud with a location - Purpose: Never treat a cloud address as a file name
fn storage_adapter_refuse_cloud(location: &str) -> Outcome<()> {
    // Conditional block: an address with a scheme needs the cloud adapter - Purpose: Say so plainly
    if location.contains("://") {
        // Return the refusal - Purpose: Exit code three
        return Err(error_model_input(format!("{location} needs the cloud_storage feature, which handles gs://, s3:// and abfss://")));
    }
    // Return success - Purpose: A local path
    Ok(())
}

// Define a function called storage_adapter_resolve with a path - Purpose: Follow links so containment cannot be dodged
fn storage_adapter_resolve(path: &str) -> PathBuf {
    // Conditional block: an existing path resolves directly - Purpose: The common case
    if let Ok(found) = std::fs::canonicalize(path) { return found; }
    // Name the parent - Purpose: A new file has no real path yet
    let parent = Path::new(path).parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(Path::new("."));
    // Join the real parent and the file name - Purpose: Where the file would appear
    match (std::fs::canonicalize(parent), Path::new(path).file_name()) {
        // Both known - Purpose: Use them
        (Ok(real), Some(name)) => real.join(name),
        // Otherwise keep the text - Purpose: Writing it will fail anyway
        _ => PathBuf::from(path),
    }
}

// Define a function called storage_adapter_relative_name with a path - Purpose: Refuse names that are not readable text
fn storage_adapter_relative_name(path: &Path) -> Outcome<String> {
    // Convert or refuse - Purpose: A rubric can only name text
    path.to_str().map(str::to_string).ok_or_else(|| error_model_input("a file name is not valid Unicode text"))
}

// Implement the adapter for local files - Purpose: The open source path
impl StorageAdapter for LocalStorage {
    // Define listing - Purpose: Walk without following links
    fn storage_adapter_list(&self, root: &str, maximum_entries: usize) -> Outcome<Vec<Entry>> {
        // Require a local path - Purpose: No cloud here
        storage_adapter_refuse_cloud(root)?;
        // Make the failure builder - Purpose: One message shape
        let fail = |what: String| error_model_input(format!("cannot read {root}: {what}"));
        // Look at the root itself - Purpose: Without following a link
        let kind = std::fs::symlink_metadata(root).map_err(|error| fail(error.to_string()))?.file_type();
        // Conditional block: a single file is its own submission - Purpose: Its relative path is its name
        if kind.is_file() {
            // Take the name - Purpose: Relative path
            let relative = storage_adapter_relative_name(Path::new(Path::new(root).file_name().unwrap_or_default()))?;
            // Return the one entry - Purpose: Done
            return Ok(vec![Entry { relative, location: root.to_string() }]);
        }
        // Conditional block: anything else that is not a folder is refused - Purpose: Links and devices
        if !kind.is_dir() { return Err(fail("it is a link or a special file".to_string())); }
        // Start the folders to visit - Purpose: A list instead of recursion, so depth cannot crash
        let mut pending = vec![PathBuf::from(root)];
        // Start the found files - Purpose: Collect them
        let mut found = Vec::new();
        // Count what was seen - Purpose: Enforce the limit
        let mut seen = 0usize;
        // Loop block: visit each folder - Purpose: Until none remain
        while let Some(folder) = pending.pop() {
            // Loop block: visit each member - Purpose: Classify it
            for member in std::fs::read_dir(&folder).map_err(|error| fail(error.to_string()))? {
                // Take the member - Purpose: Listing can fail part way
                let member = member.map_err(|error| fail(error.to_string()))?;
                // Count it - Purpose: Files and folders both count
                seen += 1;
                // Conditional block: too many members stop the run - Purpose: Bounded work
                if seen > maximum_entries { return Err(fail(format!("more than {maximum_entries} files and folders"))); }
                // Read the type without following - Purpose: Links show as links
                let kind = member.file_type().map_err(|error| fail(error.to_string()))?;
                // Name the path - Purpose: Shared by both branches
                let path = member.path();
                // Conditional block: folders are queued and files kept - Purpose: Everything else is refused
                if kind.is_dir() {
                    // Queue it - Purpose: Visit later
                    pending.push(path);
                // Otherwise a plain file is kept - Purpose: Only these are graded
                } else if kind.is_file() {
                    // Make the relative path - Purpose: Below the root
                    let relative = storage_adapter_relative_name(path.strip_prefix(root).unwrap_or(&path))?;
                    // Keep the entry - Purpose: With its full location
                    found.push(Entry { location: storage_adapter_relative_name(&path)?, relative });
                // Otherwise the file was refused - Purpose: Only two refusal codes are acceptable
                } else {
                    // Refuse - Purpose: A link could point at a secret file
                    return Err(fail(format!("{} is a link or a special file", path.display())));
                }
            }
        }
        // Sort by relative path - Purpose: Folder order differs between machines
        found.sort_by(|left, right| left.relative.cmp(&right.relative));
        // Return the files - Purpose: Done
        Ok(found)
    }
    // Define reading - Purpose: A bounded read of a plain file
    fn storage_adapter_read(&self, location: &str, limit: usize) -> Outcome<Vec<u8>> {
        // Require a local path - Purpose: No cloud here
        storage_adapter_refuse_cloud(location)?;
        // Make the failure builder - Purpose: One message shape
        let fail = |what: String| error_model_input(format!("cannot read {location}: {what}"));
        // Conditional block: only plain files are opened - Purpose: A pipe or device would never end
        if !std::fs::metadata(location).map_err(|error| fail(error.to_string()))?.is_file() { return Err(fail("it is not a plain file".to_string())); }
        // Start a buffer - Purpose: Collect the bytes
        let mut bytes = Vec::new();
        // Read one byte past the limit - Purpose: Detect an oversized file
        std::fs::File::open(location).and_then(|file| file.take(limit as u64 + 1).read_to_end(&mut bytes)).map_err(|error| fail(error.to_string()))?;
        // Conditional block: refuse the oversized file - Purpose: Bounded memory
        if bytes.len() > limit { return Err(fail(format!("it is larger than {limit} bytes"))); }
        // Return the bytes - Purpose: Done
        Ok(bytes)
    }
    // Define writing - Purpose: Write beside the target and rename, so no half file remains
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Require a local path - Purpose: No cloud here
        storage_adapter_refuse_cloud(location)?;
        // Make the failure builder - Purpose: One message shape
        let fail = |error: std::io::Error| error_model_input(format!("cannot write {location}: {error}"));
        // Name the temporary file - Purpose: Same folder as the target
        let temporary = format!("{location}.partial-{}", std::process::id());
        // Create it fresh and write - Purpose: Never follow an existing link
        std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary).and_then(|mut file| file.write_all(bytes)).map_err(fail)?;
        // Move it into place, removing it on failure - Purpose: Replace a link rather than follow it
        std::fs::rename(&temporary, location).map_err(|error| { let _ = std::fs::remove_file(&temporary); fail(error) })
    }
    // Define containment - Purpose: Compare real paths part by part
    fn storage_adapter_lies_inside(&self, inner: &str, outer: &str) -> bool {
        // Compare - Purpose: Equal counts as inside
        storage_adapter_resolve(inner).starts_with(storage_adapter_resolve(outer))
    }
}
