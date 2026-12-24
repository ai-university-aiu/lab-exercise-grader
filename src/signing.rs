// Import the error helpers - Purpose: Bad keys and results are configuration errors
use crate::error_model::{error_model_configuration, Outcome};
// Import JSON handling - Purpose: Strict parsing and canonical bytes
use crate::strict_json::{strict_json_canonical, strict_json_parse};
// Import hashes and hexadecimal - Purpose: Fingerprints
use crate::submission::{submission_hexadecimal, submission_sha256};
// Import the key readers - Purpose: OpenSSL key files
use ed25519_dalek::pkcs8::{DecodePrivateKey, DecodePublicKey};
// Import the signature types - Purpose: Sign and verify
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
// Import the JSON types - Purpose: The result document
use serde_json::{json, Value};

// Set the label signed before the result - Purpose: A signature cannot be reused for another purpose
const SIGNING_LABEL: &[u8] = b"lab_exercise_grader result version 1\n";

// Define the structure called SignedResult - Purpose: A parsed result file
pub struct SignedResult {
    // The result record - Purpose: The signed content
    pub result: Value,
    // The signer key written in the file - Purpose: Compared, never trusted
    pub public_key_hex: String,
    // The fingerprint written in the file - Purpose: Must agree with the key
    pub key_fingerprint: String,
    // The signature text - Purpose: Checked against the trusted key
    pub signature_hex: String,
}

// Define a function called signing_read_private_key with bytes - Purpose: Read a PEM private key
pub fn signing_read_private_key(bytes: &[u8]) -> Outcome<SigningKey> {
    // Decode or refuse without echoing the content - Purpose: Never print a secret
    std::str::from_utf8(bytes).ok().and_then(|text| SigningKey::from_pkcs8_pem(text).ok()).ok_or_else(|| error_model_configuration("the private key is not an Ed25519 PEM private key"))
}

// Define a function called signing_read_public_key with bytes - Purpose: Read a PEM public key
pub fn signing_read_public_key(bytes: &[u8]) -> Outcome<VerifyingKey> {
    // Decode or refuse - Purpose: Clear message
    std::str::from_utf8(bytes).ok().and_then(|text| VerifyingKey::from_public_key_pem(text).ok()).ok_or_else(|| error_model_configuration("the public key is not an Ed25519 PEM public key"))
}

// Define a function called signing_fingerprint with a key - Purpose: A short name for a key
pub fn signing_fingerprint(key: &VerifyingKey) -> String {
    // Hash the raw key - Purpose: Comparable by eye
    submission_sha256(key.as_bytes())
}

// Define a function called signing_claimed_fingerprint with a signed result - Purpose: Fingerprint the key the file says signed it
pub fn signing_claimed_fingerprint(signed: &SignedResult) -> String {
    // Hash the decoded key or say it is unreadable - Purpose: Never trust the written fingerprint
    signing_decode(&signed.public_key_hex, 32).map_or_else(|| "unreadable".to_string(), |key| submission_sha256(&key))
}

// Define a function called signing_message with a result - Purpose: The exact bytes that are signed
fn signing_message(result: &Value) -> Vec<u8> {
    // Join label and canonical form - Purpose: One byte form
    [SIGNING_LABEL, &strict_json_canonical(result)].concat()
}

// Define a function called signing_sign with a result and a key - Purpose: Produce the signed file bytes
pub fn signing_sign(result: Value, key: &SigningKey) -> Vec<u8> {
    // Sign - Purpose: Ed25519 gives the same signature for the same input
    let signature = key.sign(&signing_message(&result));
    // Name the public half - Purpose: Written for comparison
    let public = key.verifying_key();
    // Build the document - Purpose: Result plus signature
    let document = json!({"result": result, "signature": {"algorithm": "Ed25519", "public_key_hex": submission_hexadecimal(public.as_bytes()), "key_fingerprint": signing_fingerprint(&public), "signature_hex": submission_hexadecimal(&signature.to_bytes())}});
    // Write the canonical form and a newline - Purpose: A tidy text file
    [strict_json_canonical(&document), b"\n".to_vec()].concat()
}

// Define a function called signing_decode with text and a length - Purpose: Read lowercase hexadecimal of one exact size
fn signing_decode(text: &str, length: usize) -> Option<Vec<u8>> {
    // Conditional block: wrong size or letters are refused - Purpose: One spelling only
    if text.len() != length * 2 || !text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) { return None; }
    // Convert each pair - Purpose: Bytes
    (0..length).map(|index| u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).ok()).collect()
}

// Define a function called signing_parse with bytes - Purpose: Read a result file and check its shape
pub fn signing_parse(bytes: &[u8]) -> Outcome<SignedResult> {
    // Make the refusal builder - Purpose: One message shape
    let bad = |what: &str| error_model_configuration(format!("bad result file: {what}"));
    // Parse strictly - Purpose: No repeated keys
    let document = strict_json_parse(bytes).map_err(|error| bad(&error))?;
    // Require exactly the two outer fields - Purpose: Nothing unsigned rides along
    let outer = document.as_object().filter(|members| members.len() == 2).ok_or_else(|| bad("expected result and signature"))?;
    // Require the four signature fields - Purpose: Nothing unsigned rides along
    let signature = outer.get("signature").and_then(Value::as_object).filter(|members| members.len() == 4).ok_or_else(|| bad("bad signature block"))?;
    // Read a signature string - Purpose: All four are text
    let text = |key: &str| signature.get(key).and_then(Value::as_str).map(str::to_string).ok_or_else(|| bad("bad signature block"));
    // Conditional block: only one algorithm is known - Purpose: Never guess
    if text("algorithm")? != "Ed25519" { return Err(bad("unknown algorithm")); }
    // Take the result - Purpose: The signed part
    let result = outer.get("result").filter(|found| signing_shape_is_valid(found)).ok_or_else(|| bad("the result record is missing fields or has wrong types"))?.clone();
    // Return the parts - Purpose: Done
    Ok(SignedResult { result, public_key_hex: text("public_key_hex")?, key_fingerprint: text("key_fingerprint")?, signature_hex: text("signature_hex")? })
}

// Define a function called signing_shape_is_valid with a result - Purpose: Require the fields that verification reads
fn signing_shape_is_valid(result: &Value) -> bool {
    // Test for text - Purpose: Short helper
    let text = |key: &str| result[key].is_string();
    // Test one check record - Purpose: Name and outcome
    let check = |record: &Value| record["check_name"].is_string() && record["passed"].is_boolean();
    // Test one competency record - Purpose: Name, outcome and checks
    let competency = |record: &Value| record["competency_name"].is_string() && record["passed"].is_boolean() && record["checks"].as_array().is_some_and(|checks| !checks.is_empty() && checks.iter().all(check));
    // Require every field - Purpose: A partial record is refused
    result.is_object() && result["tool_name"] == "lab_exercise_grader" && text("rubric_name") && text("rubric_sha256") && text("submission_sha256") && (result["results_sha256"].is_string() || result["results_sha256"].is_null()) && result["passed"].is_boolean() && result["competencies_passed"].is_u64() && result["competencies_failed"].is_u64() && result["competencies"].as_array().is_some_and(|items| !items.is_empty() && items.iter().all(competency))
}

// Define a function called signing_problems with a signed result and the trusted key - Purpose: List why it cannot be trusted
pub fn signing_problems(signed: &SignedResult, trusted: &VerifyingKey) -> Vec<&'static str> {
    // Start with none - Purpose: Collect them
    let mut problems = Vec::new();
    // Conditional block: the file must name the trusted key - Purpose: Show a wrong signer plainly
    if signed.public_key_hex != submission_hexadecimal(trusted.as_bytes()) || signed.key_fingerprint != signing_fingerprint(trusted) { problems.push("signer_mismatch"); }
    // Decode the signature - Purpose: Exactly sixty four bytes
    let signature = signing_decode(&signed.signature_hex, 64).and_then(|bytes| Signature::from_slice(&bytes).ok());
    // Conditional block: verify strictly under the trusted key only - Purpose: The embedded key is never used
    if signature.is_none_or(|found| trusted.verify_strict(&signing_message(&signed.result), &found).is_err()) { problems.push("signature_invalid"); }
    // Take the competencies - Purpose: Recount them
    let competencies = signed.result["competencies"].as_array().cloned().unwrap_or_default();
    // Count the passing ones - Purpose: Compare with the summary
    let passed = competencies.iter().filter(|record| record["passed"] == true).count();
    // Check each competency against its checks - Purpose: A pass needs every check
    let consistent = competencies.iter().all(|record| record["passed"] == json!(record["checks"].as_array().is_some_and(|checks| checks.iter().all(|check| check["passed"] == true))));
    // Conditional block: the summary must match the outcomes - Purpose: A signed contradiction is still refused
    if !consistent || signed.result["competencies_passed"] != json!(passed) || signed.result["competencies_failed"] != json!(competencies.len() - passed) || signed.result["passed"] != json!(passed == competencies.len()) { problems.push("summary_inconsistent"); }
    // Return the list - Purpose: Empty means trustworthy
    problems
}
