// Import the shared helpers - Purpose: Workspaces
mod common;
// Import the workspace - Purpose: Real files
use common::Workspace;
// Import the property macros - Purpose: Many random inputs
use proptest::prelude::*;

// Limit the number of cases - Purpose: Each case touches the disk
proptest! {
    // Set how many cases each property runs - Purpose: Keep the run short
    #![proptest_config(ProptestConfig::with_cases(200))]

    // Mark the next function as a test - Purpose: No changed result file verifies unless it means the same
    #[test]
    // Define the function called property_changed_result_never_verifies - Purpose: Property changed result never verifies
    fn property_changed_result_never_verifies(position in any::<prop::sample::Index>(), byte in any::<u8>()) {
        // Make a workspace and grade - Purpose: A genuine result
        let workspace = Workspace::new();
        // Grade - Purpose: Produce it
        prop_assert_eq!(workspace.grade(&[]).exit_code, 0);
        // Read the meaning - Purpose: Compare later
        let original = workspace.read_json("result.json");
        // Read the bytes - Purpose: Change one
        let mut bytes = std::fs::read(workspace.root.join("result.json")).unwrap();
        // Pick the place - Purpose: Inside the file
        let place = position.index(bytes.len());
        // Change it - Purpose: One byte
        bytes[place] = byte;
        // Save - Purpose: Verify it
        workspace.write("result.json", &bytes);
        // Verify - Purpose: Observe the code
        let code = workspace.verify(&[]).exit_code;
        // Conditional block: success is only allowed for identical meaning - Purpose: Spacing changes are harmless
        if code == 0 {
            // Compare meaning - Purpose: Must be unchanged
            prop_assert_eq!(serde_json::from_slice::<serde_json::Value>(&bytes).unwrap(), original);
        // Otherwise the file was refused - Purpose: Only two refusal codes are acceptable
        } else {
            // Otherwise a finding or schema error - Purpose: Never a crash
            prop_assert!(code == 1 || code == 2);
        }
    }

    // Mark the next function as a test - Purpose: Any changed submission byte is caught
    #[test]
    // Define the function called property_changed_submission_is_caught - Purpose: Property changed submission is caught
    fn property_changed_submission_is_caught(position in any::<prop::sample::Index>(), flip in 1u8..=255) {
        // Make a workspace and grade - Purpose: A genuine result
        let workspace = Workspace::new();
        // Grade - Purpose: Produce it
        prop_assert_eq!(workspace.grade(&[]).exit_code, 0);
        // Read the script - Purpose: Change one byte
        let mut bytes = std::fs::read(workspace.root.join("work/split.py")).unwrap();
        // Pick the place - Purpose: Inside the file
        let place = position.index(bytes.len());
        // Flip bits - Purpose: Always different
        bytes[place] ^= flip;
        // Save - Purpose: Changed submission
        workspace.write("work/split.py", &bytes);
        // Verify with the folder - Purpose: Must fail
        prop_assert_eq!(workspace.verify(&["--submission", &workspace.path("work")]).exit_code, 1);
    }
}
