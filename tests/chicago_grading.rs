// Import the shared helpers - Purpose: Workspaces with real files and keys
mod common;
// Import the helpers by name - Purpose: Shorter tests
use common::{common_keys, common_rubric, common_run, Workspace};
// Import the JSON macro - Purpose: Write small rubrics
use serde_json::{json, Value};

// Define a function called one_check_rubric - Purpose: A rubric holding exactly one check
fn one_check_rubric(check: Value) -> Vec<u8> {
    // Wrap the check - Purpose: Smallest valid rubric
    json!({"schema_version": "1.0", "rubric_name": "small", "competencies": [{"competency_name": "skill", "checks": [check]}]}).to_string().into_bytes()
}

// Define a function called exit_for_check - Purpose: Grade the default submission against one check
fn exit_for_check(check: Value) -> i32 {
    // Make a workspace - Purpose: Fresh files
    let workspace = Workspace::new();
    // Replace the rubric - Purpose: Only the check under test
    workspace.write("rubric.json", &one_check_rubric(check));
    // Grade - Purpose: The exit code tells pass or fail
    workspace.grade(&[]).exit_code
}

// Mark the next function as a test - Purpose: A complete submission passes and verifies
#[test]
// Define the function called test_passing_submission_passes_and_verifies - Purpose: Test passing submission passes and verifies
fn test_passing_submission_passes_and_verifies() {
    // Make a workspace - Purpose: Passing files
    let workspace = Workspace::new();
    // Grade - Purpose: Should pass
    let graded = workspace.grade(&[]);
    // Expect zero - Purpose: All competencies passed
    assert_eq!(graded.exit_code, 0, "{}", graded.error);
    // Verify with every recheck - Purpose: Signature and hashes are good
    let checked = workspace.verify(&["--submission", &workspace.path("work"), "--rubric", &workspace.path("rubric.json")]);
    // Expect zero - Purpose: Genuine and passed
    assert_eq!(checked.exit_code, 0, "{}{}", checked.output, checked.error);
}

// Mark the next function as a test - Purpose: A failed competency is a finding and is named
#[test]
// Define the function called test_failing_competency_is_named_and_exits_one - Purpose: Test failing competency is named and exits one
fn test_failing_competency_is_named_and_exits_one() {
    // Make a workspace - Purpose: Passing files
    let workspace = Workspace::new();
    // Lower the metric - Purpose: Break one competency
    workspace.write("work/report.json", br#"{"metrics": {"accuracy": 0.5}}"#);
    // Grade - Purpose: Should fail
    assert_eq!(workspace.grade(&[]).exit_code, 1);
    // Read the result - Purpose: Inspect it
    let result = workspace.read_json("result.json");
    // Check the counts - Purpose: One passed and one failed
    assert_eq!((result["result"]["competencies_passed"].clone(), result["result"]["competencies_failed"].clone()), (json!(1), json!(1)));
    // Verify - Purpose: A genuine failing result still exits one
    assert_eq!(workspace.verify(&[]).exit_code, 1);
}

// Mark the next function as a test - Purpose: Every check kind has a passing and a failing form
#[test]
// Define the function called test_every_check_kind_passes_and_fails - Purpose: Test every check kind passes and fails
fn test_every_check_kind_passes_and_fails() {
    // Name the script hash - Purpose: Independent value from sha256sum of the script text
    let hash = { use sha2::Digest; sha2::Sha256::digest(b"split(data, random_state=42)\n").iter().map(|byte| format!("{byte:02x}")).collect::<String>() };
    // List cases as check and expected exit - Purpose: One table for all kinds
    let cases = [
        // Try file_exists expecting exit code 0 - Purpose: A passing form of this kind
        (json!({"check_name": "a", "kind": "file_exists", "path": "split.py"}), 0),
        // Try file_exists expecting exit code 1 - Purpose: A failing form of this kind
        (json!({"check_name": "a", "kind": "file_exists", "path": "missing.py"}), 1),
        // Try file_absent expecting exit code 0 - Purpose: A passing form of this kind
        (json!({"check_name": "a", "kind": "file_absent", "path": "missing.py"}), 0),
        // Try file_absent expecting exit code 1 - Purpose: A failing form of this kind
        (json!({"check_name": "a", "kind": "file_absent", "path": "split.py"}), 1),
        // Try file_sha256 expecting exit code 0 - Purpose: A passing form of this kind
        (json!({"check_name": "a", "kind": "file_sha256", "path": "split.py", "sha256": hash}), 0),
        // Try file_sha256 expecting exit code 1 - Purpose: A failing form of this kind
        (json!({"check_name": "a", "kind": "file_sha256", "path": "split.py", "sha256": "0".repeat(64)}), 1),
        // Try text_contains expecting exit code 0 - Purpose: A passing form of this kind
        (json!({"check_name": "a", "kind": "text_contains", "path": "split.py", "text": "random_state"}), 0),
        // Try text_contains expecting exit code 1 - Purpose: A failing form of this kind
        (json!({"check_name": "a", "kind": "text_contains", "path": "split.py", "text": "shuffle"}), 1),
        // Try text_absent expecting exit code 0 - Purpose: A passing form of this kind
        (json!({"check_name": "a", "kind": "text_absent", "path": "split.py", "text": "shuffle"}), 0),
        // Try text_absent expecting exit code 1 - Purpose: A failing form of this kind
        (json!({"check_name": "a", "kind": "text_absent", "path": "missing.py", "text": "shuffle"}), 1),
        // Try json_value expecting exit code 0 - Purpose: A passing form of this kind
        (json!({"check_name": "a", "kind": "json_value", "path": "report.json", "pointer": "/metrics", "operator": "exists"}), 0),
        // Try json_value expecting exit code 1 - Purpose: A failing form of this kind
        (json!({"check_name": "a", "kind": "json_value", "path": "report.json", "pointer": "/nothing", "operator": "exists"}), 1),
        // Try json_value expecting exit code 0 - Purpose: A passing form of this kind
        (json!({"check_name": "a", "kind": "json_value", "path": "report.json", "pointer": "/metrics/accuracy", "operator": "equals", "value": 0.91}), 0),
        // Try json_value expecting exit code 1 - Purpose: A failing form of this kind
        (json!({"check_name": "a", "kind": "json_value", "path": "report.json", "pointer": "/metrics/accuracy", "operator": "at_most", "value": 0.9}), 1),
        // Try json_value expecting exit code 1 - Purpose: A failing form of this kind
        (json!({"check_name": "a", "kind": "json_value", "path": "split.py", "pointer": "", "operator": "exists"}), 1),
    ];
    // Loop block: run each case - Purpose: Compare exit codes
    for (check, expected) in cases {
        // Compare - Purpose: Name the failing case
        assert_eq!(exit_for_check(check.clone()), expected, "{check}");
    }
}

// Mark the next function as a test - Purpose: Numbers compare by value and repeated keys never pass
#[test]
// Define the function called test_numbers_compare_by_value_and_repeated_keys_fail - Purpose: Test numbers compare by value and repeated keys fail
fn test_numbers_compare_by_value_and_repeated_keys_fail() {
    // Make a workspace - Purpose: Fresh files
    let workspace = Workspace::new();
    // Require the whole number one - Purpose: The file says one point zero
    workspace.write("rubric.json", &one_check_rubric(json!({"check_name": "a", "kind": "json_value", "path": "report.json", "pointer": "/n", "operator": "equals", "value": 1})));
    // Write one point zero - Purpose: Same number
    workspace.write("work/report.json", br#"{"n": 1.0}"#);
    // Expect a pass - Purpose: Value equality
    assert_eq!(workspace.grade(&[]).exit_code, 0);
    // Repeat the key - Purpose: Ambiguous evidence
    workspace.write("work/report.json", br#"{"n": 0, "n": 1}"#);
    // Expect a finding - Purpose: Never pass on ambiguity
    assert_eq!(workspace.grade(&[]).exit_code, 1);
}

// Mark the next function as a test - Purpose: Bad rubrics stop with exit code two
#[test]
// Define the function called test_bad_rubrics_exit_two - Purpose: Test bad rubrics exit two
fn test_bad_rubrics_exit_two() {
    // List bad documents - Purpose: Each breaks one rule
    let bad = [
        // List one broken rubric - Purpose: Break exactly one rule
        "not json".to_string(),
        // List one broken rubric - Purpose: Break exactly one rule
        r#"{"schema_version":"1.0","rubric_name":"a","competencies":[]}"#.to_string(),
        // List one broken rubric - Purpose: Break exactly one rule
        r#"{"schema_version":"1.0","rubric_name":"a","competencies":[{"competency_name":"b","checks":[]}]}"#.to_string(),
        // List one broken rubric - Purpose: Break exactly one rule
        r#"{"schema_version":"1.0","rubric_name":"a","rubric_name":"a","competencies":[]}"#.to_string(),
        // List one broken rubric - Purpose: Break exactly one rule
        r#"{"schema_version":"2.0","rubric_name":"a","competencies":[]}"#.to_string(),
        // List one broken rubric - Purpose: Break exactly one rule
        String::from_utf8(one_check_rubric(json!({"check_name": "a", "kind": "shell_command", "path": "x", "command": "rm"}))).unwrap(),
        // List one broken rubric - Purpose: Break exactly one rule
        String::from_utf8(one_check_rubric(json!({"check_name": "a", "kind": "file_exists", "path": "../secret"}))).unwrap(),
        // List one broken rubric - Purpose: Break exactly one rule
        String::from_utf8(one_check_rubric(json!({"check_name": "a", "kind": "file_exists", "path": "/etc/passwd"}))).unwrap(),
        // List one broken rubric - Purpose: Break exactly one rule
        String::from_utf8(one_check_rubric(json!({"check_name": "a", "kind": "file_exists", "path": "x", "extra": 1}))).unwrap(),
        // List one broken rubric - Purpose: Break exactly one rule
        String::from_utf8(one_check_rubric(json!({"check_name": "Bad Name", "kind": "file_exists", "path": "x"}))).unwrap(),
        // List one broken rubric - Purpose: Break exactly one rule
        String::from_utf8(one_check_rubric(json!({"check_name": "a", "kind": "text_contains", "path": "x", "text": ""}))).unwrap(),
        // List one broken rubric - Purpose: Break exactly one rule
        String::from_utf8(one_check_rubric(json!({"check_name": "a", "kind": "json_value", "path": "x", "pointer": "/a", "operator": "at_least", "value": "high"}))).unwrap(),
    ];
    // Loop block: grade each - Purpose: All are configuration errors
    for document in bad {
        // Make a workspace - Purpose: Fresh files
        let workspace = Workspace::new();
        // Write the bad rubric - Purpose: Under test
        workspace.write("rubric.json", document.as_bytes());
        // Expect two - Purpose: Bad rubric
        assert_eq!(workspace.grade(&[]).exit_code, 2, "{document}");
        // Expect no result - Purpose: Nothing is signed after a refusal
        assert!(!workspace.root.join("result.json").exists());
    }
}

// Mark the next function as a test - Purpose: Unreadable inputs stop with exit code three
#[test]
// Define the function called test_unreadable_inputs_exit_three - Purpose: Test unreadable inputs exit three
fn test_unreadable_inputs_exit_three() {
    // Make a workspace - Purpose: Fresh files
    let workspace = Workspace::new();
    // Remove the submission - Purpose: Nothing to grade
    std::fs::remove_dir_all(workspace.root.join("work")).unwrap();
    // Expect three - Purpose: Missing submission
    assert_eq!(workspace.grade(&[]).exit_code, 3);
    // Make it empty - Purpose: An empty folder is not a submission
    std::fs::create_dir(workspace.root.join("work")).unwrap();
    // Expect three - Purpose: No files
    assert_eq!(workspace.grade(&[]).exit_code, 3);
}

// Mark the next function as a test - Purpose: Symbolic links are never followed
#[cfg(unix)]
// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[test]
// Define the function called test_symbolic_link_in_submission_is_refused - Purpose: Test symbolic link in submission is refused
fn test_symbolic_link_in_submission_is_refused() {
    // Make a workspace - Purpose: Fresh files
    let workspace = Workspace::new();
    // Link to the private key - Purpose: The classic theft attempt
    std::os::unix::fs::symlink(workspace.root.join("private.key"), workspace.root.join("work/stolen")).unwrap();
    // Expect three - Purpose: Refused
    assert_eq!(workspace.grade(&[]).exit_code, 3);
}

// Mark the next function as a test - Purpose: An oversized file is refused
#[test]
// Define the function called test_oversized_file_is_refused - Purpose: Test oversized file is refused
fn test_oversized_file_is_refused() {
    // Make a workspace - Purpose: Fresh files
    let workspace = Workspace::new();
    // Create a sparse file just over the limit - Purpose: Cheap to make
    std::fs::File::create(workspace.root.join("work/huge")).unwrap().set_len(50 * 1024 * 1024 + 1).unwrap();
    // Expect three - Purpose: Over the limit
    assert_eq!(workspace.grade(&[]).exit_code, 3);
}

// Mark the next function as a test - Purpose: Keys and output must stay outside graded folders
#[test]
// Define the function called test_key_and_output_placement_is_guarded - Purpose: Test key and output placement is guarded
fn test_key_and_output_placement_is_guarded() {
    // Make a workspace - Purpose: Fresh files
    let workspace = Workspace::new();
    // List argument changes - Purpose: Each puts a file where it must not be
    let cases = [("--output", workspace.path("work/result.json")), ("--output", workspace.path("private.key")), ("--output", workspace.path("rubric.json")), ("--key", workspace.path("work/private.key"))];
    // Copy a key inside the submission - Purpose: For the last case
    workspace.write("work/private.key", common_keys(7).0.as_bytes());
    // Loop block: run each - Purpose: All are configuration errors
    for (flag, value) in cases {
        // Build arguments - Purpose: Replace one value
        let mut arguments: Vec<String> = ["grade", "--submission", &workspace.path("work"), "--rubric", &workspace.path("rubric.json"), "--key", &workspace.path("private.key"), "--output", &workspace.path("result.json")].iter().map(|text| text.to_string()).collect();
        // Find the flag - Purpose: Its value follows it
        let position = arguments.iter().position(|text| text == flag).unwrap();
        // Replace the value - Purpose: The misplaced path
        arguments[position + 1] = value.clone();
        // Expect two - Purpose: Refused
        assert_eq!(common_run(&arguments).exit_code, 2, "{flag} {value}");
    }
    // Check the key survived - Purpose: Never overwritten
    assert_eq!(std::fs::read_to_string(workspace.root.join("private.key")).unwrap(), common_keys(7).0);
}

// Mark the next function as a test - Purpose: The results folder is separate evidence
#[test]
// Define the function called test_results_source_needs_and_uses_the_results_folder - Purpose: Test results source needs and uses the results folder
fn test_results_source_needs_and_uses_the_results_folder() {
    // Make a workspace - Purpose: Fresh files
    let workspace = Workspace::new();
    // Ask for the grader's report - Purpose: Not the learner's
    workspace.write("rubric.json", &one_check_rubric(json!({"check_name": "a", "kind": "json_value", "source": "results", "path": "run.json", "pointer": "/passed", "operator": "equals", "value": true})));
    // Expect two without the folder - Purpose: Configuration error
    assert_eq!(workspace.grade(&[]).exit_code, 2);
    // Write the grader's report - Purpose: Evidence
    workspace.write("results/run.json", br#"{"passed": true}"#);
    // Expect a pass - Purpose: Read from the results folder
    assert_eq!(workspace.grade(&["--results", &workspace.path("results")]).exit_code, 0);
    // Verify with the folder - Purpose: Hash matches
    assert_eq!(workspace.verify(&["--results", &workspace.path("results")]).exit_code, 0);
    // Change the report - Purpose: Evidence changed after grading
    workspace.write("results/run.json", br#"{"passed": false}"#);
    // Expect one - Purpose: Caught by the hash
    assert_eq!(workspace.verify(&["--results", &workspace.path("results")]).exit_code, 1);
}

// Mark the next function as a test - Purpose: Hidden checks reveal only name and outcome
#[test]
// Define the function called test_hidden_check_is_not_revealed - Purpose: Test hidden check is not revealed
fn test_hidden_check_is_not_revealed() {
    // Make a workspace - Purpose: The default rubric has a hidden check
    let workspace = Workspace::new();
    // Grade - Purpose: Produce a result
    assert_eq!(workspace.grade(&[]).exit_code, 0);
    // Read the result text - Purpose: Search it
    let text = std::fs::read_to_string(workspace.root.join("result.json")).unwrap();
    // Expect no secret text - Purpose: The expected value stays private
    assert!(!text.contains("fit(test") && text.contains("no_test_fitting"));
    // List the rubric - Purpose: Listing hides it too
    let listed = common_run(&["list".to_string(), "--rubric".into(), workspace.path("rubric.json")]);
    // Expect the same hiding - Purpose: Name only
    assert!(listed.exit_code == 0 && !listed.output.contains("fit(test") && listed.output.contains("no_test_fitting"), "{}", listed.output);
}

// Mark the next function as a test - Purpose: Tampering, wrong signer and changed files fail
#[test]
// Define the function called test_tampering_wrong_signer_and_changed_files_fail - Purpose: Test tampering wrong signer and changed files fail
fn test_tampering_wrong_signer_and_changed_files_fail() {
    // Make a workspace - Purpose: Fresh files
    let workspace = Workspace::new();
    // Grade - Purpose: Produce a result
    assert_eq!(workspace.grade(&[]).exit_code, 0);
    // Keep the genuine text - Purpose: Restore between attacks
    let genuine = std::fs::read_to_string(workspace.root.join("result.json")).unwrap();
    // Rename a competency in the result - Purpose: Tamper
    workspace.write("result.json", genuine.replace("evaluation", "evaluatiom").as_bytes());
    // Verify - Purpose: Signature no longer matches
    let tampered = workspace.verify(&[]);
    // Expect one and the problem - Purpose: Named plainly
    assert!(tampered.exit_code == 1 && tampered.output.contains("signature_invalid"), "{}", tampered.output);
    // Restore - Purpose: Genuine again
    workspace.write("result.json", genuine.as_bytes());
    // Use another public key - Purpose: Wrong signer
    workspace.write("public.key", common_keys(9).1.as_bytes());
    // Verify - Purpose: The embedded key is not trusted
    let wrong = workspace.verify(&[]);
    // Expect one and the problem - Purpose: Named plainly
    assert!(wrong.exit_code == 1 && wrong.output.contains("signer_mismatch"), "{}", wrong.output);
    // Restore the key - Purpose: Genuine again
    workspace.write("public.key", common_keys(7).1.as_bytes());
    // Change the submission - Purpose: After grading
    workspace.write("work/split.py", b"split(data, random_state=43)\n");
    // Verify with the folder - Purpose: Hash differs
    let changed = workspace.verify(&["--submission", &workspace.path("work")]);
    // Expect one and the problem - Purpose: Named plainly
    assert!(changed.exit_code == 1 && changed.output.contains("submission_mismatch"), "{}", changed.output);
}

// Mark the next function as a test - Purpose: A signed but self contradicting result is refused
#[test]
// Define the function called test_contradicting_summary_is_refused - Purpose: Test contradicting summary is refused
fn test_contradicting_summary_is_refused() {
    // Make a workspace - Purpose: Fresh files
    let workspace = Workspace::new();
    // Grade a failing submission - Purpose: Has a failed check
    workspace.write("work/report.json", br#"{"metrics": {"accuracy": 0.1}}"#);
    // Expect one - Purpose: Failing
    assert_eq!(workspace.grade(&[]).exit_code, 1);
    // Load the result - Purpose: Forge it with the real key
    let mut document = workspace.read_json("result.json");
    // Claim a pass - Purpose: Contradicts the outcomes
    document["result"]["passed"] = json!(true);
    // Sign the forgery - Purpose: Simulate a careless or dishonest signer
    let signed = { use ed25519_dalek::Signer; let key = ed25519_dalek::SigningKey::from_bytes(&[7; 32]); let mut bytes = b"lab_exercise_grader result version 1\n".to_vec(); bytes.extend(serde_json::to_vec(&document["result"]).unwrap()); key.sign(&bytes).to_bytes().iter().map(|byte| format!("{byte:02x}")).collect::<String>() };
    // Store the signature - Purpose: Valid signature over a contradiction
    document["signature"]["signature_hex"] = json!(signed);
    // Save - Purpose: Verify it
    workspace.write("result.json", document.to_string().as_bytes());
    // Verify - Purpose: Should refuse
    let checked = workspace.verify(&[]);
    // Expect the problem - Purpose: Named plainly
    assert!(checked.exit_code == 1 && checked.output.contains("summary_inconsistent") && !checked.output.contains("signature_invalid"), "{}", checked.output);
}

// Mark the next function as a test - Purpose: Malformed results and keys are configuration errors
#[test]
// Define the function called test_malformed_result_and_key_exit_two - Purpose: Test malformed result and key exit two
fn test_malformed_result_and_key_exit_two() {
    // Make a workspace - Purpose: Fresh files
    let workspace = Workspace::new();
    // Write a key that is not a key - Purpose: Bad key
    workspace.write("private.key", b"hello");
    // Expect two - Purpose: Bad key
    assert_eq!(workspace.grade(&[]).exit_code, 2);
    // Write a broken result - Purpose: Not a result
    workspace.write("result.json", br#"{"result": {}}"#);
    // Expect two - Purpose: Schema error
    assert_eq!(workspace.verify(&[]).exit_code, 2);
    // Expect two for an unknown command - Purpose: Usage error
    assert_eq!(common_run(&["frobnicate".to_string()]).exit_code, 2);
}

// Mark the next function as a test - Purpose: Grading twice gives the same bytes
#[test]
// Define the function called test_grading_is_deterministic_and_path_independent - Purpose: Test grading is deterministic and path independent
fn test_grading_is_deterministic_and_path_independent() {
    // Make two workspaces - Purpose: Different absolute paths
    let (first, second) = (Workspace::new(), Workspace::new());
    // Grade both - Purpose: Same content
    assert_eq!((first.grade(&[]).exit_code, second.grade(&[]).exit_code), (0, 0));
    // Compare bytes - Purpose: Byte identical
    assert_eq!(std::fs::read(first.root.join("result.json")).unwrap(), std::fs::read(second.root.join("result.json")).unwrap());
}

// Mark the next function as a test - Purpose: A single file can be a submission
#[test]
// Define the function called test_single_file_submission_uses_its_file_name - Purpose: Test single file submission uses its file name
fn test_single_file_submission_uses_its_file_name() {
    // Make a workspace - Purpose: Fresh files
    let workspace = Workspace::new();
    // Require the file by name - Purpose: Relative path is the file name
    workspace.write("rubric.json", &one_check_rubric(json!({"check_name": "a", "kind": "file_exists", "path": "split.py"})));
    // Grade the file itself - Purpose: Not a folder
    let answer = common_run(&["grade".to_string(), "--submission".into(), workspace.path("work/split.py"), "--rubric".into(), workspace.path("rubric.json"), "--key".into(), workspace.path("private.key"), "--output".into(), workspace.path("result.json")]);
    // Expect a pass - Purpose: Found
    assert_eq!(answer.exit_code, 0, "{}", answer.error);
}

// Mark the next function as a test - Purpose: A learner must not supply the rubric or the grader's evidence
#[test]
// Define the function called test_rubric_and_results_must_be_apart_from_the_submission - Purpose: Defect found in review
fn test_rubric_and_results_must_be_apart_from_the_submission() {
    // Make a workspace - Purpose: Fresh files
    let workspace = Workspace::new();
    // Put the results folder inside the submission - Purpose: Learner controlled evidence
    workspace.write("work/results/run.json", br#"{"passed": true}"#);
    // Expect two - Purpose: Refused
    assert_eq!(workspace.grade(&["--results", &workspace.path("work/results")]).exit_code, 2);
    // Name the submission itself as results - Purpose: Same problem
    assert_eq!(workspace.grade(&["--results", &workspace.path("work")]).exit_code, 2);
    // Name a parent of the submission as results - Purpose: Overlap either way
    assert_eq!(workspace.grade(&["--results", &workspace.path("")]).exit_code, 2);
    // Copy the rubric into the submission - Purpose: Learner controlled rules
    workspace.write("work/rubric.json", common_rubric().to_string().as_bytes());
    // Build a command using that rubric - Purpose: Should be refused
    let arguments: Vec<String> = ["grade", "--submission", &workspace.path("work"), "--rubric", &workspace.path("work/rubric.json"), "--key", &workspace.path("private.key"), "--output", &workspace.path("result.json")].iter().map(|text| text.to_string()).collect();
    // Expect two - Purpose: Refused
    assert_eq!(common_run(&arguments).exit_code, 2);
}

// Mark the next function as a test - Purpose: The signer shown comes from the key, not from a claimed fingerprint
#[test]
// Define the function called test_signer_fingerprint_is_computed_from_the_key - Purpose: Defect found in review
fn test_signer_fingerprint_is_computed_from_the_key() {
    // Make a workspace - Purpose: Fresh files
    let workspace = Workspace::new();
    // Grade - Purpose: Signed by seed seven
    assert_eq!(workspace.grade(&[]).exit_code, 0);
    // Load the result - Purpose: Alter the claim
    let mut document = workspace.read_json("result.json");
    // Claim a false fingerprint - Purpose: Impersonation attempt
    document["signature"]["key_fingerprint"] = json!("0".repeat(64));
    // Save - Purpose: Verify it
    workspace.write("result.json", document.to_string().as_bytes());
    // Verify - Purpose: Read the report
    let report: Value = serde_json::from_str(&workspace.verify(&[]).output).unwrap();
    // Expect the computed fingerprint and a problem - Purpose: The claim is not repeated
    assert_eq!((report["signer_key_fingerprint"] == report["trusted_key_fingerprint"], report["verified"].clone()), (true, json!(false)));
}
