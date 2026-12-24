// Import the rubric types - Purpose: What to evaluate
use crate::rubric::{Check, Kind, Operator, Rubric, Source};
// Import the strict parser - Purpose: Ambiguous evidence never passes
use crate::strict_json::strict_json_parse;
// Import snapshots and hashes - Purpose: The bytes under test
use crate::submission::{submission_sha256, Snapshot};
// Import the JSON types - Purpose: Build the result
use serde_json::{json, Value};

// Define a function called grading_equal with two values - Purpose: Deep equality where numbers compare by value
fn grading_equal(left: &Value, right: &Value) -> bool {
    // Choose by the pair of types - Purpose: Numbers need care
    match (left, right) {
        // Two numbers - Purpose: Compare by value
        (Value::Number(_), Value::Number(_)) => grading_order(left, right) == Some(std::cmp::Ordering::Equal),
        // Two lists - Purpose: Item by item
        (Value::Array(first), Value::Array(second)) => first.len() == second.len() && first.iter().zip(second).all(|(one, two)| grading_equal(one, two)),
        // Two objects - Purpose: Member by member
        (Value::Object(first), Value::Object(second)) => first.len() == second.len() && first.iter().all(|(key, one)| second.get(key).is_some_and(|two| grading_equal(one, two))),
        // Anything else - Purpose: Plain equality
        _ => left == right,
    }
}

// Define a function called grading_order with two values - Purpose: Compare numbers without losing whole number precision
fn grading_order(left: &Value, right: &Value) -> Option<std::cmp::Ordering> {
    // Read a whole number - Purpose: Signed or unsigned
    let whole = |value: &Value| value.as_i64().map(i128::from).or_else(|| value.as_u64().map(i128::from));
    // Conditional block: two whole numbers compare exactly - Purpose: No rounding
    if let (Some(first), Some(second)) = (whole(left), whole(right)) { return Some(first.cmp(&second)); }
    // Otherwise compare as decimals - Purpose: Ordinary numbers
    left.as_f64()?.partial_cmp(&right.as_f64()?)
}

// Define a function called grading_json with bytes, a pointer and an operator - Purpose: Judge one JSON value
fn grading_json(bytes: &[u8], pointer: &str, operator: &Operator) -> (bool, &'static str) {
    // Parse strictly or fail the check - Purpose: A finding, not an error
    let Ok(document) = strict_json_parse(bytes) else { return (false, "file is not unambiguous JSON") };
    // Find the value or fail - Purpose: A missing value never passes
    let Some(value) = document.pointer(pointer) else { return (false, "pointer not found") };
    // Apply the operator - Purpose: One rule each
    let passed = match operator {
        // Presence is enough - Purpose: Found above
        Operator::Exists => true,
        // Same value - Purpose: Numbers by value
        Operator::Equals(expected) => grading_equal(value, expected),
        // Not below - Purpose: Only numbers can pass
        Operator::AtLeast(expected) => value.is_number() && grading_order(value, expected).is_some_and(|order| order.is_ge()),
        // Not above - Purpose: Only numbers can pass
        Operator::AtMost(expected) => value.is_number() && grading_order(value, expected).is_some_and(|order| order.is_le()),
    };
    // Return the outcome with words - Purpose: No file content is echoed
    (passed, if passed { "value satisfies the condition" } else { "value does not satisfy the condition" })
}

// Define a function called grading_check with a check and a snapshot - Purpose: Decide pass or fail without running anything
fn grading_check(check: &Check, snapshot: &Snapshot) -> (bool, &'static str) {
    // Find the file - Purpose: May be missing
    let file = snapshot.files.get(&check.path);
    // Conditional block: absence is decided by the lookup alone - Purpose: The one check that wants no file
    if matches!(check.kind, Kind::FileAbsent) { return (file.is_none(), if file.is_none() { "file absent" } else { "file unexpectedly present" }); }
    // Require the file - Purpose: Every other kind needs it
    let Some(bytes) = file else { return (false, "file missing") };
    // Choose by kind - Purpose: One test each
    match &check.kind {
        // Presence - Purpose: Already found
        Kind::FileExists | Kind::FileAbsent => (true, "file present"),
        // Hash - Purpose: Exact content
        Kind::FileSha256(expected) => if &submission_sha256(bytes) == expected { (true, "hash matches") } else { (false, "hash differs") },
        // Contains - Purpose: Exact bytes search
        Kind::TextContains(text) => if memchr::memmem::find(bytes, text.as_bytes()).is_some() { (true, "text found") } else { (false, "text not found") },
        // Absent - Purpose: Exact bytes search
        Kind::TextAbsent(text) => if memchr::memmem::find(bytes, text.as_bytes()).is_none() { (true, "text absent") } else { (false, "forbidden text found") },
        // JSON - Purpose: Delegate
        Kind::JsonValue { pointer, operator } => grading_json(bytes, pointer, operator),
    }
}

// Define a function called grading_kind_name with a kind - Purpose: The rubric word for a kind
pub fn grading_kind_name(kind: &Kind) -> &'static str {
    // Choose the word - Purpose: Same words as the rubric
    match kind {
        // Presence - Purpose: Word
        Kind::FileExists => "file_exists",
        // Absence - Purpose: Word
        Kind::FileAbsent => "file_absent",
        // Hash - Purpose: Word
        Kind::FileSha256(_) => "file_sha256",
        // Contains - Purpose: Word
        Kind::TextContains(_) => "text_contains",
        // Lacks - Purpose: Word
        Kind::TextAbsent(_) => "text_absent",
        // JSON - Purpose: Word
        Kind::JsonValue { .. } => "json_value",
    }
}

// Define a function called grading_source_name with a source - Purpose: The rubric word for a source
pub fn grading_source_name(source: Source) -> &'static str {
    // Choose the word - Purpose: Same words as the rubric
    match source { Source::Submission => "submission", Source::Results => "results" }
}

// Define a function called grading_evaluate with a rubric, its hash and the snapshots - Purpose: Build the result record
pub fn grading_evaluate(rubric: &Rubric, rubric_hash: &str, submission: &Snapshot, results: Option<&Snapshot>) -> Value {
    // Collect competency outcomes - Purpose: In rubric order
    let mut outcomes = Vec::new();
    // Count passes - Purpose: Summary
    let mut passed_count = 0usize;
    // Loop block: grade each competency - Purpose: All its checks must pass
    for competency in &rubric.competencies {
        // Collect check outcomes - Purpose: In rubric order
        let mut checks = Vec::new();
        // Assume success until a check fails - Purpose: Lists are never empty
        let mut all = true;
        // Loop block: grade each check - Purpose: Record every outcome
        for check in &competency.checks {
            // Pick the folder - Purpose: The command line requires results when named
            let snapshot = match check.source { Source::Submission => Some(submission), Source::Results => results };
            // Decide - Purpose: A missing folder never passes
            let (passed, detail) = snapshot.map_or((false, "no results folder"), |found| grading_check(check, found));
            // Fold into the competency - Purpose: One failure fails it
            all &= passed;
            // Start the record with what is always shown - Purpose: Hidden checks show only this
            let mut record = json!({"check_name": check.name, "hidden": check.hidden, "passed": passed, "source": grading_source_name(check.source)});
            // Conditional block: open checks also show details - Purpose: Never reveal a hidden rule
            if !check.hidden {
                // Add the kind - Purpose: What was tested
                record["kind"] = json!(grading_kind_name(&check.kind));
                // Add the path - Purpose: Where
                record["path"] = json!(check.path);
                // Add the words - Purpose: Why
                record["detail"] = json!(detail);
            }
            // Keep the record - Purpose: Done with this check
            checks.push(record);
        }
        // Count the competency - Purpose: Summary
        passed_count += usize::from(all);
        // Keep the competency - Purpose: With its checks
        outcomes.push(json!({"competency_name": competency.name, "passed": all, "checks": checks}));
    }
    // Return the record - Purpose: No time stamp or machine name, so runs repeat exactly
    json!({"schema_version": "1.0", "tool_name": "lab_exercise_grader", "tool_version": env!("CARGO_PKG_VERSION"), "rubric_name": rubric.name, "rubric_sha256": rubric_hash, "submission_sha256": submission.content_hash, "submission_file_count": submission.files.len(), "results_sha256": results.map(|found| found.content_hash.clone()), "passed": passed_count == rubric.competencies.len(), "competencies_passed": passed_count, "competencies_failed": rubric.competencies.len() - passed_count, "competencies": outcomes})
}
