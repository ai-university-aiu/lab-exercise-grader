// Compile only with the feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Import the shared helpers - Purpose: Keys and the rubric
mod common;
// Import the helpers by name - Purpose: Shorter tests
use common::{common_keys, common_rubric};
// Import the cloud adapter - Purpose: The unit under test
use lab_exercise_grader::cloud_storage::{CloudLocation, CloudStorage, CloudStoreFactory};
// Import the program entry - Purpose: Whole commands against a fake store
use lab_exercise_grader::command_line::command_line_execute;
// Import the result type - Purpose: The factory signature
use lab_exercise_grader::error_model::Outcome;
// Import the trait - Purpose: Call the adapter directly
use lab_exercise_grader::storage_adapter::StorageAdapter;
// Import the in memory store - Purpose: A stand in for every cloud
use object_store::{memory::InMemory, path::Path, ObjectStore, ObjectStoreExt, PutPayload};
// Import Arc - Purpose: Share the store
use std::sync::Arc;

// Define the structure called FakeFactory - Purpose: Every container maps to one memory store
struct FakeFactory(Arc<InMemory>);

// Implement the factory - Purpose: No network is touched
impl CloudStoreFactory for FakeFactory {
    // Define opening - Purpose: Hand out the memory store
    fn cloud_storage_open_store(&self, _location: &CloudLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Share it - Purpose: Same objects for all
        Ok(self.0.clone())
    }
}

// Define a function called seeded - Purpose: An adapter whose store holds a passing submission
fn seeded() -> CloudStorage {
    // Make the store - Purpose: Empty
    let store = Arc::new(InMemory::new());
    // Make a runtime - Purpose: The store is asynchronous
    let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
    // Loop block: add each object - Purpose: Submission, rubric and public key
    for (name, bytes) in [("work/split.py", "random_state=42".to_string()), ("work/report.json", r#"{"metrics":{"accuracy":1}}"#.to_string()), ("workshop/other", "not part of work".to_string()), ("marked/a", "a".to_string()), ("marked", "an object with the folder name".to_string()), ("rubric.json", common_rubric().to_string()), ("public.key", common_keys(7).1)] {
        // Store it - Purpose: Seed
        runtime.block_on(store.put(&Path::from(name), PutPayload::from(bytes.into_bytes()))).unwrap();
    }
    // Build the adapter - Purpose: With the fake factory
    CloudStorage::cloud_storage_new(Box::new(FakeFactory(store)))
}

// Mark the next function as a test - Purpose: Grade and verify with cloud addresses on all three platforms
#[test]
// Define the function called test_grade_and_verify_with_cloud_addresses - Purpose: Test grade and verify with cloud addresses
fn test_grade_and_verify_with_cloud_addresses() {
    // Loop block: each address form - Purpose: Three platforms
    for base in ["gs://bucket", "s3://bucket", "abfss://container@account.dfs.core.windows.net"] {
        // Make the adapter - Purpose: Seeded
        let storage = seeded();
        // Make a local key - Purpose: The private key stays local
        let key = std::env::temp_dir().join(format!("lab_exercise_grader_cloud_{}_{}.key", std::process::id(), &base[..2]));
        // Write it - Purpose: Seed seven
        std::fs::write(&key, common_keys(7).0).unwrap();
        // Name the locations - Purpose: Cloud addresses
        let (work, rubric, output, public) = (format!("{base}/work/"), format!("{base}/rubric.json"), format!("{base}/out/result.json"), format!("{base}/public.key"));
        // Build the grade command - Purpose: Cloud in and out
        let grade: Vec<String> = ["grade", "--submission", &work, "--rubric", &rubric, "--key", &key.to_string_lossy(), "--output", &output].iter().map(|text| text.to_string()).collect();
        // Grade - Purpose: Passes
        let graded = command_line_execute(&grade, &storage);
        // Expect success - Purpose: Show errors
        assert_eq!(graded.exit_code, 0, "{}", graded.error);
        // Build the verify command - Purpose: Recheck the folder
        let verify: Vec<String> = ["verify", "--result", &output, "--public_key", &public, "--submission", &work].iter().map(|text| text.to_string()).collect();
        // Expect success - Purpose: Round trip
        assert_eq!(command_line_execute(&verify, &storage).exit_code, 0);
        // Remove the key - Purpose: Clean up
        std::fs::remove_file(key).unwrap();
    }
}

// Mark the next function as a test - Purpose: Listing, containment, limits and bad addresses
#[test]
// Define the function called test_listing_containment_limits_and_bad_addresses - Purpose: Test listing containment limits and bad addresses
fn test_listing_containment_limits_and_bad_addresses() {
    // Make the adapter - Purpose: Seeded
    let storage = seeded();
    // List the folder - Purpose: A sibling with a longer name is not included
    let names: Vec<String> = storage.storage_adapter_list("s3://bucket/work", 10).unwrap().into_iter().map(|entry| entry.relative).collect();
    // Expect the two files - Purpose: Sorted
    assert_eq!(names, ["report.json", "split.py"]);
    // List one object - Purpose: Its relative path is its name
    assert_eq!(storage.storage_adapter_list("s3://bucket/work/split.py", 10).unwrap()[0].relative, "split.py");
    // List a folder that shares its name with an object - Purpose: The folder contents are graded
    let marked: Vec<String> = storage.storage_adapter_list("s3://bucket/marked", 10).unwrap().into_iter().map(|entry| entry.relative).collect();
    // Expect the file inside - Purpose: Never only the marker
    assert_eq!(marked, ["a"]);
    // Expect the entry limit - Purpose: Bounded work
    assert!(storage.storage_adapter_list("s3://bucket/work", 1).is_err());
    // Expect the size limit - Purpose: Bounded memory
    assert!(storage.storage_adapter_read("s3://bucket/work/split.py", 3).is_err());
    // Expect containment - Purpose: Below counts
    assert!(storage.storage_adapter_lies_inside("s3://bucket/work/result.json", "s3://bucket/work/"));
    // Expect no containment - Purpose: A sibling or another bucket is outside
    assert!(!storage.storage_adapter_lies_inside("s3://bucket/workshop/x", "s3://bucket/work") && !storage.storage_adapter_lies_inside("s3://other/work/x", "s3://bucket/work"));
    // Loop block: bad addresses are refused - Purpose: Never guess
    for bad in ["ftp://host/x", "s3:///x", "s3://bucket/a/../b", "abfss://@account.dfs.core.windows.net/x"] {
        // Expect a refusal - Purpose: Unreadable
        assert!(storage.storage_adapter_read(bad, 100).is_err(), "{bad}");
    }
}
