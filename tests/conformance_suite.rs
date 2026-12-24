// Import the shared helpers - Purpose: Keys from seeds
mod common;
// Import the helpers by name - Purpose: Shorter tests
use common::{common_keys, common_run};

// Define a function called expect_file with a path and bytes - Purpose: Byte exact comparison
fn expect_file(path: &str, actual: &[u8]) {
    // Compare with the recorded file - Purpose: Any change is deliberate or a defect
    assert_eq!(String::from_utf8_lossy(actual), String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default()), "{path}");
}

// Mark the next function as a test - Purpose: Each case grades, lists and verifies to exact bytes
#[test]
// Define the function called test_conformance_cases_are_byte_exact - Purpose: Test conformance cases are byte exact
fn test_conformance_cases_are_byte_exact() {
    // Find the cases - Purpose: One folder each
    let cases: Vec<_> = std::fs::read_dir(format!("{}/conformance/cases", env!("CARGO_MANIFEST_DIR"))).unwrap().map(|entry| entry.unwrap().path()).collect();
    // Require some cases - Purpose: An empty suite proves nothing
    assert!(cases.len() >= 2);
    // Loop block: run each case - Purpose: Same answers everywhere
    for case in cases {
        // Name a file inside the case - Purpose: Short helper
        let file = |name: &str| case.join(name).to_string_lossy().to_string();
        // Make a scratch folder - Purpose: Key and output live outside the case
        let scratch = std::env::temp_dir().join(format!("lab_exercise_grader_conformance_{}_{}", std::process::id(), case.file_name().unwrap().to_string_lossy()));
        // Create it - Purpose: Hold the outputs
        std::fs::create_dir_all(&scratch).unwrap();
        // Name the key and output - Purpose: Scratch paths
        let (key, output) = (scratch.join("private.key").to_string_lossy().to_string(), scratch.join("result.json").to_string_lossy().to_string());
        // Write the seed seven key - Purpose: The recorded signatures use it
        std::fs::write(&key, common_keys(7).0).unwrap();
        // Build the grade arguments - Purpose: With results when the case has them
        let mut arguments: Vec<String> = vec!["grade".into(), "--submission".into(), file("submission"), "--rubric".into(), file("rubric.json"), "--key".into(), key, "--output".into(), output.clone()];
        // Conditional block: add the results folder - Purpose: Only some cases
        if case.join("results").is_dir() { arguments.extend(["--results".to_string(), file("results")]); }
        // Grade - Purpose: Produce the result
        let graded = common_run(&arguments);
        // Compare the exit code - Purpose: Recorded in the case
        expect_file(&file("expected_exit_code.txt"), format!("{}\n", graded.exit_code).as_bytes());
        // Compare the result file - Purpose: Byte exact
        expect_file(&file("expected_result.json"), &std::fs::read(&output).unwrap_or_default());
        // Compare the listing - Purpose: Byte exact
        expect_file(&file("expected_list.json"), common_run(&["list".into(), "--rubric".into(), file("rubric.json")]).output.as_bytes());
        // Verify the recorded result - Purpose: A committed public key accepts it
        let verified = common_run(&["verify".into(), "--result".into(), file("expected_result.json"), "--public_key".into(), file("public_key.pem"), "--submission".into(), file("submission")]);
        // Expect the same verdict - Purpose: Genuine result
        assert_eq!(verified.exit_code, graded.exit_code, "{}{}", verified.output, verified.error);
        // Remove the scratch folder - Purpose: Clean up
        std::fs::remove_dir_all(scratch).unwrap();
    }
}
