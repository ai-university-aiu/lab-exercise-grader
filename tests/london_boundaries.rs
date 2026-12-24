// Import the shared helpers - Purpose: Keys and the rubric
mod common;
// Import the helpers by name - Purpose: Shorter tests
use common::{common_keys, common_rubric};
// Import the program entry - Purpose: Run commands against a fake
use lab_exercise_grader::command_line::command_line_execute;
// Import the error types - Purpose: The fake fails like real storage
use lab_exercise_grader::error_model::{error_model_input, Outcome};
// Import the trait - Purpose: The fake implements it
use lab_exercise_grader::storage_adapter::{Entry, StorageAdapter};
// Import interior mutability - Purpose: The fake records calls
use std::cell::RefCell;
// Import maps - Purpose: The fake holds files
use std::collections::BTreeMap;

// Derive an empty default - Purpose: Easy construction
#[derive(Default)]
// Define the structure called RecordingStorage - Purpose: A stand in that remembers every call
struct RecordingStorage {
    // The files - Purpose: Location to bytes
    files: RefCell<BTreeMap<String, Vec<u8>>>,
    // The calls - Purpose: Inspect order and count
    calls: RefCell<Vec<String>>,
}

// Implement the adapter - Purpose: Behave like storage without a disk
impl StorageAdapter for RecordingStorage {
    // Define listing - Purpose: Files below the root
    fn storage_adapter_list(&self, root: &str, _maximum_entries: usize) -> Outcome<Vec<Entry>> {
        // Record the call - Purpose: Inspect later
        self.calls.borrow_mut().push(format!("list {root}"));
        // Return matching files - Purpose: Sorted by the map
        Ok(self.files.borrow().keys().filter_map(|key| key.strip_prefix(&format!("{root}/")).map(|relative| Entry { relative: relative.to_string(), location: key.clone() })).collect())
    }
    // Define reading - Purpose: Return the bytes
    fn storage_adapter_read(&self, location: &str, _limit: usize) -> Outcome<Vec<u8>> {
        // Record the call - Purpose: Inspect later
        self.calls.borrow_mut().push(format!("read {location}"));
        // Look up the file - Purpose: Missing is unreadable
        self.files.borrow().get(location).cloned().ok_or_else(|| error_model_input("missing"))
    }
    // Define writing - Purpose: Keep the bytes
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Record the call - Purpose: Inspect later
        self.calls.borrow_mut().push(format!("write {location}"));
        // Store - Purpose: Readable afterwards
        self.files.borrow_mut().insert(location.to_string(), bytes.to_vec());
        // Succeed - Purpose: Fake never fails here
        Ok(())
    }
    // Define containment - Purpose: Text prefix rule
    fn storage_adapter_lies_inside(&self, inner: &str, outer: &str) -> bool {
        // Compare text - Purpose: Equal or below
        inner == outer || inner.starts_with(&format!("{outer}/"))
    }
}

// Define a function called fake_with - Purpose: A fake holding a rubric, a key and a submission
fn fake_with(rubric: &str) -> RecordingStorage {
    // Make the fake - Purpose: Empty
    let fake = RecordingStorage::default();
    // Loop block: add each file - Purpose: A passing submission
    for (name, bytes) in [("rubric", rubric.to_string()), ("key", common_keys(7).0), ("work/split.py", "random_state=42".to_string()), ("work/report.json", r#"{"metrics":{"accuracy":1}}"#.to_string())] {
        // Insert the file - Purpose: Seed the fake
        fake.files.borrow_mut().insert(name.to_string(), bytes.into_bytes());
    }
    // Return it - Purpose: Ready
    fake
}

// Define a function called grade_on - Purpose: Run grade against a fake
fn grade_on(fake: &RecordingStorage, output: &str) -> i32 {
    // Build arguments - Purpose: Fake locations
    let arguments: Vec<String> = ["grade", "--submission", "work", "--rubric", "rubric", "--key", "key", "--output", output].iter().map(|text| text.to_string()).collect();
    // Run - Purpose: Same program, fake storage
    command_line_execute(&arguments, fake).exit_code
}

// Mark the next function as a test - Purpose: Each submitted file is read exactly once and the write is last
#[test]
// Define the function called test_each_file_is_read_once_and_written_last - Purpose: Test each file is read once and written last
fn test_each_file_is_read_once_and_written_last() {
    // Make the fake - Purpose: Valid rubric
    let fake = fake_with(&common_rubric().to_string());
    // Grade - Purpose: Passes
    assert_eq!(grade_on(&fake, "out"), 0);
    // Take the calls - Purpose: Inspect
    let calls = fake.calls.borrow();
    // Count reads of the script - Purpose: Two checks use it but it is read once
    assert_eq!(calls.iter().filter(|call| *call == "read work/split.py").count(), 1);
    // Check the order - Purpose: Nothing is written before grading ends
    assert_eq!(calls.last().unwrap(), "write out");
}

// Mark the next function as a test - Purpose: A bad rubric stops before the submission is touched
#[test]
// Define the function called test_bad_rubric_never_lists_the_submission - Purpose: Test bad rubric never lists the submission
fn test_bad_rubric_never_lists_the_submission() {
    // Make the fake - Purpose: Broken rubric
    let fake = fake_with("{}");
    // Grade - Purpose: Refused
    assert_eq!(grade_on(&fake, "out"), 2);
    // Expect no listing and no write - Purpose: Fail early
    assert!(fake.calls.borrow().iter().all(|call| !call.starts_with("list") && !call.starts_with("write")));
}

// Mark the next function as a test - Purpose: A refused output location writes nothing
#[test]
// Define the function called test_output_inside_submission_writes_nothing - Purpose: Test output inside submission writes nothing
fn test_output_inside_submission_writes_nothing() {
    // Make the fake - Purpose: Valid rubric
    let fake = fake_with(&common_rubric().to_string());
    // Grade into the submission - Purpose: Refused
    assert_eq!(grade_on(&fake, "work/result"), 2);
    // Expect no write - Purpose: Guarded
    assert!(fake.calls.borrow().iter().all(|call| !call.starts_with("write")));
}

// Mark the next function as a test - Purpose: A private key in a cloud location is refused without reading
#[test]
// Define the function called test_private_key_must_be_local - Purpose: Test private key must be local
fn test_private_key_must_be_local() {
    // Make the fake - Purpose: Valid rubric
    let fake = fake_with(&common_rubric().to_string());
    // Build arguments with a cloud key - Purpose: Not allowed
    let arguments: Vec<String> = ["grade", "--submission", "work", "--rubric", "rubric", "--key", "s3://bucket/key", "--output", "out"].iter().map(|text| text.to_string()).collect();
    // Run - Purpose: Refused
    assert_eq!(command_line_execute(&arguments, &fake).exit_code, 2);
    // Expect no read of it - Purpose: Never fetched
    assert!(fake.calls.borrow().iter().all(|call| call != "read s3://bucket/key"));
}
