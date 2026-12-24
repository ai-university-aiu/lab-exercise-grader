// Import the shared helpers - Purpose: Real runs produce the documents
mod common;
// Import the helpers by name - Purpose: Shorter tests
use common::{common_rubric, common_run, Workspace};
// Import the JSON value - Purpose: Documents
use serde_json::Value;

// Define a function called check with a schema name and a document - Purpose: Validate against a shipped schema
fn check(name: &str, document: &Value) {
    // Read the schema - Purpose: The published file
    let schema: Value = serde_json::from_slice(&std::fs::read(format!("{}/schemas/{name}.schema.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    // Build the validator - Purpose: Fails on a broken schema
    let validator = jsonschema::validator_for(&schema).unwrap();
    // Collect the complaints - Purpose: Show them all
    let errors: Vec<String> = validator.iter_errors(document).map(|error| error.to_string()).collect();
    // Expect none - Purpose: The document conforms
    assert!(errors.is_empty(), "{name}: {errors:?}");
}

// Mark the next function as a test - Purpose: Every document the tool reads or writes matches its schema
#[test]
// Define the function called test_every_document_matches_its_schema - Purpose: Test every document matches its schema
fn test_every_document_matches_its_schema() {
    // Make a workspace - Purpose: Real run
    let workspace = Workspace::new();
    // Grade - Purpose: Result and summary
    let graded = workspace.grade(&[]);
    // Check the rubric - Purpose: Input format
    check("rubric", &common_rubric());
    // Check the summary - Purpose: Grade report
    check("grade_summary", &serde_json::from_str(&graded.output).unwrap());
    // Check the result file - Purpose: Signed result
    check("signed_result", &workspace.read_json("result.json"));
    // Check the verification report - Purpose: Verify output
    check("verification_report", &serde_json::from_str(&workspace.verify(&[]).output).unwrap());
    // List - Purpose: Listing output
    let listed = common_run(&["list".to_string(), "--rubric".into(), workspace.path("rubric.json")]);
    // Check the listing - Purpose: List output
    check("rubric_listing", &serde_json::from_str(&listed.output).unwrap());
    // Provoke an error - Purpose: Error response
    workspace.write("rubric.json", b"{}");
    // Check the error response - Purpose: Standard error
    check("error_response", &serde_json::from_str(&workspace.grade(&[]).error).unwrap());
}
