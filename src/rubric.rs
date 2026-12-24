// Import the error helpers - Purpose: Bad rubrics are configuration errors
use crate::error_model::{error_model_configuration, Outcome};
// Import the strict parser - Purpose: Refuse repeated keys
use crate::strict_json::strict_json_parse;
// Import the JSON types - Purpose: Walk the document
use serde_json::{Map, Value};
// Import sets - Purpose: Unique names
use std::collections::BTreeSet;

// Set the largest number of checks - Purpose: Keep results within their size limit
pub const RUBRIC_MAXIMUM_CHECKS: usize = 2000;

// Derive copy and comparison - Purpose: Small value used in several places
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
// Define the enumeration called Source - Purpose: Where a check looks
pub enum Source {
    // The learner's files - Purpose: The default
    Submission,
    // The grader's own reports - Purpose: Stronger evidence
    Results,
}

// Define the enumeration called Operator - Purpose: How a JSON value is judged
pub enum Operator {
    // The value is present - Purpose: Any value
    Exists,
    // The value is the same - Purpose: Numbers by value
    Equals(Value),
    // The number is this or more - Purpose: Thresholds
    AtLeast(Value),
    // The number is this or less - Purpose: Ceilings
    AtMost(Value),
}

// Define the enumeration called Kind - Purpose: The six check kinds, none of which runs anything
pub enum Kind {
    // The file is present - Purpose: Presence
    FileExists,
    // The file is not present - Purpose: Absence
    FileAbsent,
    // The file has this hash - Purpose: Exact content
    FileSha256(String),
    // The file holds this text - Purpose: Required usage
    TextContains(String),
    // The file lacks this text - Purpose: Forbidden usage
    TextAbsent(String),
    // A value inside a JSON file - Purpose: Reports and metrics
    JsonValue { pointer: String, operator: Operator },
}

// Define the structure called Check - Purpose: One yes or no test
pub struct Check {
    // The check name - Purpose: Shown in results
    pub name: String,
    // The relative path - Purpose: Which file
    pub path: String,
    // The source - Purpose: Which folder
    pub source: Source,
    // The hidden flag - Purpose: Keep details private
    pub hidden: bool,
    // The kind - Purpose: What to test
    pub kind: Kind,
}

// Define the structure called Competency - Purpose: A named skill and its checks
pub struct Competency {
    // The name - Purpose: Shown in results
    pub name: String,
    // The checks - Purpose: All must pass
    pub checks: Vec<Check>,
}

// Define the structure called Rubric - Purpose: The whole grading rule
pub struct Rubric {
    // The name - Purpose: Shown in results
    pub name: String,
    // The competencies - Purpose: Graded in order
    pub competencies: Vec<Competency>,
}

// Define a function called rubric_bad with a message - Purpose: Short way to refuse
fn rubric_bad(message: impl std::fmt::Display) -> crate::error_model::Failure {
    // Return the configuration error - Purpose: Exit code two
    error_model_configuration(format!("bad rubric: {message}"))
}

// Define a function called rubric_object with a value and allowed keys - Purpose: Require an object with no unknown field
fn rubric_object<'a>(value: &'a Value, allowed: &[&str], place: &str) -> Outcome<&'a Map<String, Value>> {
    // Require an object - Purpose: Fields are named
    let members = value.as_object().ok_or_else(|| rubric_bad(format!("{place} must be an object")))?;
    // Conditional block: an unknown field is refused - Purpose: A misspelled field must not be ignored
    if let Some(key) = members.keys().find(|key| !allowed.contains(&key.as_str())) { return Err(rubric_bad(format!("{place} has the unknown field \"{key}\""))); }
    // Return the object - Purpose: Hand it over
    Ok(members)
}

// Define a function called rubric_text with an object and a key - Purpose: Require a non empty string
fn rubric_text<'a>(members: &'a Map<String, Value>, key: &str) -> Outcome<&'a str> {
    // Find a non empty string - Purpose: Refuse anything else
    members.get(key).and_then(Value::as_str).filter(|text| !text.is_empty()).ok_or_else(|| rubric_bad(format!("{key} must be a non empty string")))
}

// Define a function called rubric_name with an object, a key and the names seen - Purpose: Require a unique snake case name
fn rubric_name(members: &Map<String, Value>, key: &str, seen: &mut BTreeSet<String>) -> Outcome<String> {
    // Read the text - Purpose: Must exist
    let name = rubric_text(members, key)?;
    // Conditional block: only lowercase letters, digits and underscores - Purpose: Whole word snake case names
    if !name.chars().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '_') { return Err(rubric_bad(format!("{key} \"{name}\" must be lowercase snake_case"))); }
    // Conditional block: a repeated name is refused - Purpose: Results must be unambiguous
    if !seen.insert(name.to_string()) { return Err(rubric_bad(format!("{key} \"{name}\" is used twice"))); }
    // Return the name - Purpose: Done
    Ok(name.to_string())
}

// Define a function called rubric_list with an object and a key - Purpose: Require a non empty list
fn rubric_list<'a>(members: &'a Map<String, Value>, key: &str) -> Outcome<&'a Vec<Value>> {
    // Find a non empty list - Purpose: Nothing passes by checking nothing
    members.get(key).and_then(Value::as_array).filter(|items| !items.is_empty()).ok_or_else(|| rubric_bad(format!("{key} must be a non empty list")))
}

// Define a function called rubric_check with a value and the names seen - Purpose: Read one check
fn rubric_check(value: &Value, seen: &mut BTreeSet<String>) -> Outcome<Check> {
    // Read the kind first - Purpose: It decides the allowed fields
    let kind_name = value.get("kind").and_then(Value::as_str).unwrap_or("");
    // Choose the extra fields - Purpose: Each kind has its own
    let extra: &[&str] = match kind_name {
        // Presence needs none - Purpose: Path only
        "file_exists" | "file_absent" => &[],
        // Hash needs the hash - Purpose: Expected value
        "file_sha256" => &["sha256"],
        // Text needs the text - Purpose: Expected value
        "text_contains" | "text_absent" => &["text"],
        // JSON needs three - Purpose: Where, how and what
        "json_value" => &["pointer", "operator", "value"],
        // Anything else is refused - Purpose: No command checks exist
        other => return Err(rubric_bad(format!("unknown check kind \"{other}\""))),
    };
    // Join the common and extra fields - Purpose: The allowed set
    let allowed: Vec<&str> = ["check_name", "kind", "path", "source", "hidden"].iter().chain(extra).copied().collect();
    // Require the object - Purpose: No unknown fields
    let members = rubric_object(value, &allowed, "a check")?;
    // Read the path - Purpose: Which file
    let path = rubric_text(members, "path")?;
    // Conditional block: the path must stay inside the folder - Purpose: No escape to other files
    if path.contains('\\') || path.contains('\0') || path.split('/').any(|part| part.is_empty() || part == "." || part == "..") { return Err(rubric_bad(format!("path \"{path}\" must be relative with no empty, dot or dot-dot part"))); }
    // Read the source - Purpose: Submission unless stated
    let source = match members.get("source").map(|found| found.as_str()) {
        // Not given or submission - Purpose: The default
        None | Some(Some("submission")) => Source::Submission,
        // The grader's folder - Purpose: Stated
        Some(Some("results")) => Source::Results,
        // Anything else - Purpose: Refuse
        _ => return Err(rubric_bad("source must be submission or results")),
    };
    // Read the hidden flag - Purpose: False unless stated
    let hidden = match members.get("hidden") { None => false, Some(found) => found.as_bool().ok_or_else(|| rubric_bad("hidden must be true or false"))? };
    // Build the kind - Purpose: With its expected value
    let kind = match kind_name {
        // Presence - Purpose: No value
        "file_exists" => Kind::FileExists,
        // Absence - Purpose: No value
        "file_absent" => Kind::FileAbsent,
        // Hash - Purpose: Sixty four lowercase hexadecimal digits
        "file_sha256" => Kind::FileSha256(Some(rubric_text(members, "sha256")?).filter(|text| text.len() == 64 && text.chars().all(|letter| matches!(letter, '0'..='9' | 'a'..='f'))).ok_or_else(|| rubric_bad("sha256 must be 64 lowercase hexadecimal digits"))?.to_string()),
        // Contains - Purpose: Required text
        "text_contains" => Kind::TextContains(rubric_text(members, "text")?.to_string()),
        // Absent - Purpose: Forbidden text
        "text_absent" => Kind::TextAbsent(rubric_text(members, "text")?.to_string()),
        // JSON value - Purpose: Pointer and operator
        _ => rubric_json_value(members)?,
    };
    // Return the check - Purpose: Done
    Ok(Check { name: rubric_name(members, "check_name", seen)?, path: path.to_string(), source, hidden, kind })
}

// Define a function called rubric_json_value with a check object - Purpose: Read the pointer and operator
fn rubric_json_value(members: &Map<String, Value>) -> Outcome<Kind> {
    // Read the pointer - Purpose: Empty means the whole document
    let pointer = members.get("pointer").and_then(Value::as_str).filter(|text| text.is_empty() || text.starts_with('/')).ok_or_else(|| rubric_bad("pointer must be a JSON Pointer"))?;
    // Read the expected value - Purpose: Needed by three operators
    let value = members.get("value");
    // Build the operator - Purpose: Check the value type now
    let operator = match (rubric_text(members, "operator")?, value) {
        // Exists takes no value - Purpose: Presence only
        ("exists", None) => Operator::Exists,
        // Equals takes any value - Purpose: Exact answer
        ("equals", Some(found)) => Operator::Equals(found.clone()),
        // At least takes a number - Purpose: Threshold
        ("at_least", Some(found)) if found.is_number() => Operator::AtLeast(found.clone()),
        // At most takes a number - Purpose: Ceiling
        ("at_most", Some(found)) if found.is_number() => Operator::AtMost(found.clone()),
        // Anything else - Purpose: Refuse
        _ => return Err(rubric_bad("operator and value do not fit together")),
    };
    // Return the kind - Purpose: Done
    Ok(Kind::JsonValue { pointer: pointer.to_string(), operator })
}

// Define a function called rubric_parse with bytes - Purpose: Turn a document into a rubric or refuse it
pub fn rubric_parse(bytes: &[u8]) -> Outcome<Rubric> {
    // Parse strictly - Purpose: No repeated keys
    let document = strict_json_parse(bytes).map_err(rubric_bad)?;
    // Require the outer object - Purpose: Three fields
    let members = rubric_object(&document, &["schema_version", "rubric_name", "competencies"], "the rubric")?;
    // Conditional block: only version one point zero is known - Purpose: Never guess a format
    if rubric_text(members, "schema_version")? != "1.0" { return Err(rubric_bad("schema_version must be \"1.0\"")); }
    // Track competency names - Purpose: Unique
    let mut names = BTreeSet::new();
    // Collect competencies - Purpose: In rubric order
    let mut competencies = Vec::new();
    // Count checks - Purpose: Enforce the limit
    let mut total = 0usize;
    // Loop block: read each competency - Purpose: Validate all before grading
    for value in rubric_list(members, "competencies")? {
        // Require the object - Purpose: Two fields
        let competency = rubric_object(value, &["competency_name", "checks"], "a competency")?;
        // Track check names - Purpose: Unique inside the competency
        let mut seen = BTreeSet::new();
        // Read the checks - Purpose: Stop at the first bad one
        let checks = rubric_list(competency, "checks")?.iter().map(|check| rubric_check(check, &mut seen)).collect::<Outcome<Vec<_>>>()?;
        // Add to the count - Purpose: Across the rubric
        total += checks.len();
        // Keep the competency - Purpose: Name it
        competencies.push(Competency { name: rubric_name(competency, "competency_name", &mut names)?, checks });
    }
    // Conditional block: refuse an enormous rubric - Purpose: Bounded result
    if total > RUBRIC_MAXIMUM_CHECKS { return Err(rubric_bad(format!("more than {RUBRIC_MAXIMUM_CHECKS} checks"))); }
    // Return the rubric - Purpose: Done
    Ok(Rubric { name: rubric_text(members, "rubric_name")?.to_string(), competencies })
}
