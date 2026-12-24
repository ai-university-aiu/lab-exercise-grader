// Import the error helpers - Purpose: Turn failures into exit codes
use crate::error_model::{error_model_configuration, error_model_exit_code, error_model_name, Outcome};
// Import grading - Purpose: Evaluate and name kinds
use crate::grading::{grading_evaluate, grading_kind_name, grading_source_name};
// Import the rubric reader - Purpose: Parse rubrics
use crate::rubric::{rubric_parse, Source};
// Import signing - Purpose: Keys, signatures and result files
use crate::signing::{signing_claimed_fingerprint, signing_fingerprint, signing_parse, signing_problems, signing_read_private_key, signing_read_public_key, signing_sign};
// Import the trait - Purpose: Commands take any storage
use crate::storage_adapter::StorageAdapter;
// Import snapshots and hashes - Purpose: Content hashes
use crate::submission::{submission_sha256, submission_snapshot};
// Import the command parser - Purpose: Read arguments
use clap::{Parser, Subcommand};
// Import the JSON types - Purpose: Reports
use serde_json::{json, Value};

// Set the rubric size limit - Purpose: Bounded memory
const RUBRIC_MAXIMUM_BYTES: usize = 1024 * 1024;
// Set the result size limit - Purpose: Bounded memory
const RESULT_MAXIMUM_BYTES: usize = 4 * 1024 * 1024;
// Set the key size limit - Purpose: Bounded memory
const KEY_MAXIMUM_BYTES: usize = 4 * 1024;

// Define the structure called Answer - Purpose: What one run produces
pub struct Answer {
    // The exit code - Purpose: The contract
    pub exit_code: i32,
    // Standard output - Purpose: Machine readable report
    pub output: String,
    // Standard error - Purpose: Error response
    pub error: String,
}

// Derive the parser - Purpose: Help text comes from these comments
#[derive(Parser)]
// Name the program - Purpose: Help and version
#[command(name = "lab_exercise_grader", version, about = "Check submitted files against a rubric without running them, and sign the result.")]
// Define the structure called Settings - Purpose: The parsed command line
struct Settings {
    // The chosen command - Purpose: One of three
    #[command(subcommand)]
    // Hold the chosen command - Purpose: Selects what runs
    command: Command,
}

// Derive the subcommands - Purpose: One variant each
#[derive(Subcommand)]
// Define the enumeration called Command - Purpose: The three commands
enum Command {
    /// Grade a submission against a rubric and sign the result.
    // Name the grade command - Purpose: Check and sign
    Grade {
        /// Folder or file to grade. It is only read, never run.
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long)]
        // Take the submission location - Purpose: The files to grade
        submission: String,
        /// Rubric file in JSON.
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long)]
        // Take the rubric location - Purpose: The grading rules
        rubric: String,
        /// Local Ed25519 private key in PEM form.
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long)]
        // Take the private key path - Purpose: Signs the result
        key: String,
        /// Where to write the signed result.
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long)]
        // Take the output location - Purpose: Receives the result
        output: String,
        /// Folder of reports the grader produced, for checks with source results.
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long)]
        // Take an optional results folder - Purpose: Evidence the grader produced
        results: Option<String>,
    },
    /// Verify a signed result with a trusted public key.
    // Name the verify command - Purpose: Test a signed result
    Verify {
        /// Signed result file.
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long)]
        // Take the result location - Purpose: The file to verify
        result: String,
        /// Trusted Ed25519 public key in PEM form.
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long = "public_key")]
        // Take the public key location - Purpose: The trust anchor
        public_key: String,
        /// Also recheck the submission hash.
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long)]
        // Take an optional submission - Purpose: Recheck its hash
        submission: Option<String>,
        /// Also recheck the rubric hash.
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long)]
        // Take an optional rubric - Purpose: Recheck its hash
        rubric: Option<String>,
        /// Also recheck the results folder hash.
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long)]
        // Take an optional results folder - Purpose: Evidence the grader produced
        results: Option<String>,
    },
    /// List the competencies and checks of a rubric.
    // Name the list command - Purpose: Show a rubric
    List {
        /// Rubric file in JSON.
        // Apply the attribute below to the next item - Purpose: Control how the compiler treats it
        #[arg(long)]
        // Take the rubric location - Purpose: The grading rules
        rubric: String,
    },
}

// Define a function called command_line_grade - Purpose: Check, sign and write
fn command_line_grade(storage: &dyn StorageAdapter, submission: &str, rubric_location: &str, key_location: &str, output: &str, results: Option<&str>) -> Outcome<(i32, Value)> {
    // Read the rubric - Purpose: Validate before touching anything else
    let rubric_bytes = storage.storage_adapter_read(rubric_location, RUBRIC_MAXIMUM_BYTES)?;
    // Parse it - Purpose: Refuse bad rubrics early
    let rubric = rubric_parse(&rubric_bytes)?;
    // Conditional block: the private key stays local - Purpose: Never fetch a secret over a network
    if key_location.contains("://") { return Err(error_model_configuration("the private key must be a local file")); }
    // Read and decode the key - Purpose: Fail before grading
    let key = signing_read_private_key(&storage.storage_adapter_read(key_location, KEY_MAXIMUM_BYTES)?)?;
    // Loop block: keep the key and output out of graded folders - Purpose: A learner must not hold the key or change the hash
    for folder in std::iter::once(submission).chain(results) {
        // Conditional block: refuse a misplaced file - Purpose: Exit code two
        if storage.storage_adapter_lies_inside(key_location, folder) || storage.storage_adapter_lies_inside(output, folder) { return Err(error_model_configuration(format!("the key and the output must lie outside {folder}"))); }
    }
    // Conditional block: the rubric must not come from the learner - Purpose: The learner would set the rules
    if storage.storage_adapter_lies_inside(rubric_location, submission) { return Err(error_model_configuration("the rubric must lie outside the submission")); }
    // Conditional block: the results folder and the submission must not overlap - Purpose: A learner must not supply the grader's evidence
    if results.is_some_and(|folder| storage.storage_adapter_lies_inside(folder, submission) || storage.storage_adapter_lies_inside(submission, folder)) { return Err(error_model_configuration("the results folder and the submission must not contain each other")); }
    // Loop block: never overwrite an input - Purpose: Protect the key and rubric
    for input in [key_location, rubric_location] {
        // Conditional block: the same file both ways means equal - Purpose: Exit code two
        if storage.storage_adapter_lies_inside(output, input) && storage.storage_adapter_lies_inside(input, output) { return Err(error_model_configuration(format!("the output must not overwrite {input}"))); }
    }
    // Conditional block: a rubric that names results needs them - Purpose: Fail instead of guessing
    if results.is_none() && rubric.competencies.iter().flat_map(|competency| &competency.checks).any(|check| check.source == Source::Results) { return Err(error_model_configuration("this rubric names the results source, so --results is required")); }
    // Read the submission - Purpose: Once
    let graded = submission_snapshot(storage, submission)?;
    // Read the results folder if given - Purpose: Once
    let produced = results.map(|location| submission_snapshot(storage, location)).transpose()?;
    // Evaluate - Purpose: Nothing is executed
    let result = grading_evaluate(&rubric, &submission_sha256(&rubric_bytes), &graded, produced.as_ref());
    // Summarize - Purpose: Names for the report
    let report = command_line_summary(&result, &signing_fingerprint(&key.verifying_key()), output);
    // Choose the code - Purpose: One when any competency failed
    let code = if result["passed"] == true { 0 } else { 1 };
    // Sign and write - Purpose: The one file written
    storage.storage_adapter_write(output, &signing_sign(result, &key))?;
    // Return the outcome - Purpose: Done
    Ok((code, report))
}

// Define a function called command_line_names with a result and an outcome - Purpose: Names of competencies with that outcome
fn command_line_names(result: &Value, passed: bool) -> Vec<Value> {
    // Filter and take names - Purpose: In rubric order
    result["competencies"].as_array().into_iter().flatten().filter(|record| record["passed"] == passed).map(|record| record["competency_name"].clone()).collect()
}

// Define a function called command_line_summary - Purpose: The short report of a grading run
fn command_line_summary(result: &Value, fingerprint: &str, output: &str) -> Value {
    // Build the report - Purpose: What passed, what failed and who signed
    json!({"passed": result["passed"], "competencies_passed": command_line_names(result, true), "competencies_failed": command_line_names(result, false), "signer_key_fingerprint": fingerprint, "output": output})
}

// Define a function called command_line_verify - Purpose: Test signature, summary and requested hashes
fn command_line_verify(storage: &dyn StorageAdapter, result_location: &str, key_location: &str, submission: Option<&str>, rubric: Option<&str>, results: Option<&str>) -> Outcome<(i32, Value)> {
    // Read and parse the result - Purpose: Shape errors are exit code two
    let signed = signing_parse(&storage.storage_adapter_read(result_location, RESULT_MAXIMUM_BYTES)?)?;
    // Read the trusted key - Purpose: The only trust anchor
    let trusted = signing_read_public_key(&storage.storage_adapter_read(key_location, KEY_MAXIMUM_BYTES)?)?;
    // Check signature and summary - Purpose: Collect problems
    let mut problems = signing_problems(&signed, &trusted);
    // Conditional block: recheck the submission - Purpose: Changed files are caught
    if let Some(location) = submission && signed.result["submission_sha256"] != json!(submission_snapshot(storage, location)?.content_hash) { problems.push("submission_mismatch"); }
    // Conditional block: recheck the rubric - Purpose: A swapped rubric is caught
    if let Some(location) = rubric && signed.result["rubric_sha256"] != json!(submission_sha256(&storage.storage_adapter_read(location, RUBRIC_MAXIMUM_BYTES)?)) { problems.push("rubric_mismatch"); }
    // Conditional block: recheck the results folder - Purpose: Changed evidence is caught
    if let Some(location) = results && signed.result["results_sha256"] != json!(submission_snapshot(storage, location)?.content_hash) { problems.push("results_mismatch"); }
    // Decide trust - Purpose: No problem at all
    let verified = problems.is_empty();
    // Read the signed verdict - Purpose: Only meaningful when verified
    let passed = verified && signed.result["passed"] == true;
    // Compute the signer fingerprint from the file's key - Purpose: A written claim is never repeated
    let signer = signing_claimed_fingerprint(&signed);
    // Show names only from a trusted result - Purpose: Never repeat unverified claims
    let names = |outcome: bool| if verified { command_line_names(&signed.result, outcome) } else { Vec::new() };
    // Build the report - Purpose: Machine readable
    let report = json!({"verified": verified, "passed": passed, "problems": problems, "signer_key_fingerprint": signer, "trusted_key_fingerprint": signing_fingerprint(&trusted), "competencies_passed": names(true), "competencies_failed": names(false)});
    // Return zero only for genuine and passed - Purpose: Safe for scripts
    Ok((if passed { 0 } else { 1 }, report))
}

// Define a function called command_line_list - Purpose: Show a rubric without revealing hidden rules
fn command_line_list(storage: &dyn StorageAdapter, rubric_location: &str) -> Outcome<(i32, Value)> {
    // Read and parse - Purpose: Same rules as grading
    let rubric = rubric_parse(&storage.storage_adapter_read(rubric_location, RUBRIC_MAXIMUM_BYTES)?)?;
    // Describe each competency - Purpose: Names and checks
    let competencies: Vec<Value> = rubric.competencies.iter().map(|competency| json!({"competency_name": competency.name, "checks": competency.checks.iter().map(|check| if check.hidden { json!({"check_name": check.name, "hidden": true}) } else { json!({"check_name": check.name, "hidden": false, "kind": grading_kind_name(&check.kind), "path": check.path, "source": grading_source_name(check.source)}) }).collect::<Vec<_>>()})).collect();
    // Return the listing - Purpose: Always success when valid
    Ok((0, json!({"rubric_name": rubric.name, "competencies": competencies})))
}

// Define a function called command_line_execute with arguments and storage - Purpose: Run one command
pub fn command_line_execute(arguments: &[String], storage: &dyn StorageAdapter) -> Answer {
    // Parse the arguments after the program name - Purpose: Help and mistakes are handled here
    let settings = match Settings::try_parse_from(std::iter::once("lab_exercise_grader".to_string()).chain(arguments.iter().cloned())) {
        // Parsed - Purpose: Continue
        Ok(settings) => settings,
        // Help and version succeed - Purpose: Exit zero with the text
        Err(problem) if !problem.use_stderr() => return Answer { exit_code: 0, output: problem.to_string(), error: String::new() },
        // A usage mistake - Purpose: Exit code two
        Err(problem) => return Answer { exit_code: 2, output: String::new(), error: problem.to_string() },
    };
    // Run the chosen command - Purpose: Each returns a code and a report
    let outcome = match &settings.command {
        // Grade - Purpose: Delegate
        Command::Grade { submission, rubric, key, output, results } => command_line_grade(storage, submission, rubric, key, output, results.as_deref()),
        // Verify - Purpose: Delegate
        Command::Verify { result, public_key, submission, rubric, results } => command_line_verify(storage, result, public_key, submission.as_deref(), rubric.as_deref(), results.as_deref()),
        // List - Purpose: Delegate
        Command::List { rubric } => command_line_list(storage, rubric),
    };
    // Shape the answer - Purpose: Reports on output, errors on error
    match outcome {
        // Success or finding - Purpose: One JSON line
        Ok((exit_code, report)) => Answer { exit_code, output: format!("{report}\n"), error: String::new() },
        // Failure - Purpose: JSON error response
        Err(failure) => Answer { exit_code: error_model_exit_code(failure.kind), output: String::new(), error: format!("{}\n", json!({"error": {"kind": error_model_name(failure.kind), "message": failure.message}})) },
    }
}
