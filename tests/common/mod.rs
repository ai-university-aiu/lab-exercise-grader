// Allow unused helpers - Purpose: Each test file uses a different subset
#![allow(dead_code)]
// Import the key encoders - Purpose: Make test keys at run time, so no private key is committed
use ed25519_dalek::pkcs8::{spki::der::pem::LineEnding, EncodePrivateKey, EncodePublicKey};
// Import the signing key - Purpose: Build a key from a fixed seed
use ed25519_dalek::SigningKey;
// Import the program entry - Purpose: Tests run the real commands
use lab_exercise_grader::command_line::{command_line_execute, Answer};
// Import the local adapter - Purpose: Chicago School tests use real files
use lab_exercise_grader::storage_adapter::LocalStorage;
// Import the JSON value - Purpose: Read reports
use serde_json::{json, Value};
// Import paths - Purpose: Build file names
use std::path::PathBuf;
// Import atomics - Purpose: Give every workspace a unique name
use std::sync::atomic::{AtomicUsize, Ordering};

// Keep a counter - Purpose: Unique folders inside one process
static COUNTER: AtomicUsize = AtomicUsize::new(0);

// Define a function called common_keys with a seed byte - Purpose: Give a private and public key in PEM text
pub fn common_keys(seed: u8) -> (String, String) {
    // Build the key - Purpose: The same seed gives the same key
    let key = SigningKey::from_bytes(&[seed; 32]);
    // Encode the private half - Purpose: The format OpenSSL writes
    let private = key.to_pkcs8_pem(LineEnding::LF).unwrap().to_string();
    // Encode the public half - Purpose: The format OpenSSL writes
    let public = key.verifying_key().to_public_key_pem(LineEnding::LF).unwrap();
    // Return both - Purpose: Callers write them to files
    (private, public)
}

// Define the structure called Workspace - Purpose: A temporary folder with a rubric, keys and a submission
pub struct Workspace {
    // The folder - Purpose: Everything lives below it
    pub root: PathBuf,
}

// Implement removal - Purpose: Leave no files behind
impl Drop for Workspace {
    // Define drop - Purpose: Delete the folder
    fn drop(&mut self) {
        // Remove it, ignoring failure - Purpose: Cleanup must not fail a test
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

// Define a function called common_rubric - Purpose: The two competency rubric most tests use
pub fn common_rubric() -> Value {
    // Return the rubric - Purpose: One source check, one results check, one hidden check
    json!({"schema_version": "1.0", "rubric_name": "data_splitting_exercise", "competencies": [
        // Give the competency data_splitting - Purpose: Group its checks
        {"competency_name": "data_splitting", "checks": [
            // Give the check split_script_present - Purpose: One rule of the rubric under test
            {"check_name": "split_script_present", "kind": "file_exists", "path": "split.py"},
            // Give the check seed_fixed - Purpose: One rule of the rubric under test
            {"check_name": "seed_fixed", "kind": "text_contains", "path": "split.py", "text": "random_state=42"},
            // Give the check no_test_fitting - Purpose: One rule of the rubric under test
            {"check_name": "no_test_fitting", "kind": "text_absent", "path": "split.py", "text": "fit(test", "hidden": true}]},
        // Give the competency evaluation - Purpose: Group its checks
        {"competency_name": "evaluation", "checks": [
            // Give the check accuracy_high_enough - Purpose: One rule of the rubric under test
            {"check_name": "accuracy_high_enough", "kind": "json_value", "path": "report.json", "pointer": "/metrics/accuracy", "operator": "at_least", "value": 0.8}]}]})
}

// Implement the workspace - Purpose: Set up and run commands
impl Workspace {
    // Define a function called new - Purpose: A passing submission with keys and rubric
    pub fn new() -> Workspace {
        // Count this workspace - Purpose: Unique name
        let number = COUNTER.fetch_add(1, Ordering::SeqCst);
        // Name the folder - Purpose: Unique across processes too
        let root = std::env::temp_dir().join(format!("lab_exercise_grader_test_{}_{number}", std::process::id()));
        // Remove leftovers - Purpose: Start clean
        let _ = std::fs::remove_dir_all(&root);
        // Make the folder - Purpose: Hold the files
        std::fs::create_dir_all(&root).unwrap();
        // Build the value - Purpose: Use its helpers
        let workspace = Workspace { root };
        // Make the keys - Purpose: Seed seven is the normal signer
        let (private, public) = common_keys(7);
        // Write the private key - Purpose: Grading needs it
        workspace.write("private.key", private.as_bytes());
        // Write the public key - Purpose: Verifying needs it
        workspace.write("public.key", public.as_bytes());
        // Write the rubric - Purpose: Grading needs it
        workspace.write("rubric.json", common_rubric().to_string().as_bytes());
        // Write the script - Purpose: A passing submission
        workspace.write("work/split.py", b"split(data, random_state=42)\n");
        // Write the report - Purpose: A passing metric
        workspace.write("work/report.json", br#"{"metrics": {"accuracy": 0.91}}"#);
        // Return it - Purpose: Ready for tests
        workspace
    }

    // Define a function called path with a name - Purpose: Full path text of a file in the workspace
    pub fn path(&self, name: &str) -> String {
        // Join and convert - Purpose: Commands take text
        self.root.join(name).to_string_lossy().to_string()
    }

    // Define a function called write with a name and bytes - Purpose: Create a file and its folders
    pub fn write(&self, name: &str, bytes: &[u8]) {
        // Build the path - Purpose: Below the root
        let path = self.root.join(name);
        // Make parent folders - Purpose: Nested names work
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        // Write the bytes - Purpose: Create the file
        std::fs::write(path, bytes).unwrap();
    }

    // Define a function called read_json with a name - Purpose: Load a produced document
    pub fn read_json(&self, name: &str) -> Value {
        // Read and parse - Purpose: Fail loudly if not JSON
        serde_json::from_slice(&std::fs::read(self.root.join(name)).unwrap()).unwrap()
    }

    // Define a function called grade with extra arguments - Purpose: Run the grade command
    pub fn grade(&self, extra: &[&str]) -> Answer {
        // Build the usual arguments - Purpose: One place for the command shape
        let mut arguments = vec!["grade".to_string(), "--submission".into(), self.path("work"), "--rubric".into(), self.path("rubric.json"), "--key".into(), self.path("private.key"), "--output".into(), self.path("result.json")];
        // Add the extra ones - Purpose: Results folders and the like
        arguments.extend(extra.iter().map(|text| text.to_string()));
        // Run - Purpose: Real storage
        common_run(&arguments)
    }

    // Define a function called verify with extra arguments - Purpose: Run the verify command
    pub fn verify(&self, extra: &[&str]) -> Answer {
        // Build the usual arguments - Purpose: One place for the command shape
        let mut arguments = vec!["verify".to_string(), "--result".into(), self.path("result.json"), "--public_key".into(), self.path("public.key")];
        // Add the extra ones - Purpose: Hash rechecks
        arguments.extend(extra.iter().map(|text| text.to_string()));
        // Run - Purpose: Real storage
        common_run(&arguments)
    }
}

// Define a function called common_run with arguments - Purpose: Execute one command on real files
pub fn common_run(arguments: &[String]) -> Answer {
    // Call the program - Purpose: Same path as the binary
    command_line_execute(arguments, &LocalStorage)
}
