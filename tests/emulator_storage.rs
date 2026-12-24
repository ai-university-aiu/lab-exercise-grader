// Compile only with the feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Import the shared helpers - Purpose: Keys and the rubric
mod common;
// Import the helpers by name - Purpose: Shorter tests
use common::{common_keys, common_rubric, Workspace};
// Import base sixty four - Purpose: The Azure development signature
use base64::{engine::general_purpose::STANDARD, Engine};
// Import the keyed hash - Purpose: The Azure development signature
use hmac::{Hmac, Mac};
// Import process running - Purpose: Run the real program with emulator settings
use std::process::Command;

// Set the published Azurite development key - Purpose: A public test value, not a secret of anyone
const AZURITE_KEY: &str = "Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==";

// Define a function called enabled - Purpose: Emulator tests run only when asked
fn enabled() -> bool {
    // Read the switch - Purpose: A plain test run uses no network
    let on = std::env::var("EMULATOR_TESTS").is_ok_and(|value| value == "1");
    // Say when skipped - Purpose: Never look tested when not
    if !on { println!("SKIPPED: set EMULATOR_TESTS=1 to run against the local emulators"); }
    // Return the switch - Purpose: Callers leave early
    on
}

// Define a function called curl with arguments - Purpose: Prepare containers without the adapter
fn curl(arguments: &[&str]) -> String {
    // Run and capture the status code - Purpose: Local only
    let output = Command::new("curl").args(["-s", "-o", "/dev/null", "-m", "30", "-w", "%{http_code}"]).args(arguments).output().unwrap();
    // Return the code text - Purpose: Callers check it
    String::from_utf8_lossy(&output.stdout).to_string()
}

// Define a function called azure_container with a method and a name - Purpose: Create or delete a container with the development key
fn azure_container(method: &str, container: &str) -> String {
    // Get the date in the required form - Purpose: Signed header
    let date = String::from_utf8(Command::new("date").args(["-u", "+%a, %d %b %Y %H:%M:%S GMT"]).output().unwrap().stdout).unwrap().trim().to_string();
    // Build the text to sign - Purpose: The shared key rule
    let text = format!("{method}\n{}x-ms-date:{date}\nx-ms-version:2021-08-06\n/devstoreaccount1/devstoreaccount1/{container}\nrestype:container", "\n".repeat(11));
    // Start the keyed hash - Purpose: With the development key
    let mut hash = Hmac::<sha2::Sha256>::new_from_slice(&STANDARD.decode(AZURITE_KEY).unwrap()).unwrap();
    // Feed the text - Purpose: Sign it
    hash.update(text.as_bytes());
    // Format the header - Purpose: Shared key form
    let authorization = format!("Authorization: SharedKey devstoreaccount1:{}", STANDARD.encode(hash.finalize().into_bytes()));
    // Send the request - Purpose: Local emulator
    curl(&["-X", method, "-H", &format!("x-ms-date: {date}"), "-H", "x-ms-version: 2021-08-06", "-H", "Content-Type:", "-H", &authorization, &format!("http://127.0.0.1:10000/devstoreaccount1/{container}?restype=container")])
}

// Define a function called run with environment and arguments - Purpose: Run the built program
fn run(environment: &[(&str, &str)], arguments: &[&str]) -> (i32, String) {
    // Execute with only the given cloud settings - Purpose: No real credential can leak in
    let output = Command::new(env!("CARGO_BIN_EXE_lab_exercise_grader")).env_clear().envs(environment.iter().copied()).args(arguments).output().unwrap();
    // Return code and text - Purpose: For assertions
    (output.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)))
}

// Define a function called round_trip with environment, base address and a seeder - Purpose: Grade from and to an emulator, then verify
fn round_trip(environment: &[(&str, &str)], base: &str, seed: &dyn Fn(&str, &std::path::Path)) {
    // Make local files - Purpose: Key, and copies to upload
    let workspace = Workspace::new();
    // Loop block: upload the inputs - Purpose: Submission, rubric and public key
    for name in ["work/split.py", "work/report.json", "rubric.json", "public.key"] { seed(name, &workspace.root.join(name)); }
    // Name the locations - Purpose: Emulator addresses
    let (work, rubric, output, public, key) = (format!("{base}/work"), format!("{base}/rubric.json"), format!("{base}/out/result.json"), format!("{base}/public.key"), workspace.path("private.key"));
    // Grade - Purpose: Read and write through the adapter
    let (code, text) = run(environment, &["grade", "--submission", &work, "--rubric", &rubric, "--key", &key, "--output", &output]);
    // Expect success - Purpose: Show the answer
    assert_eq!(code, 0, "{text}");
    // Verify - Purpose: Read the written result back
    let (code, text) = run(environment, &["verify", "--result", &output, "--public_key", &public, "--submission", &work, "--rubric", &rubric]);
    // Expect success - Purpose: Round trip
    assert_eq!(code, 0, "{text}");
    // Keep the helpers used - Purpose: The shared rubric and keys define the files
    let _ = (common_rubric(), common_keys(7));
}

// Mark the next function as a test - Purpose: Amazon form against moto
#[test]
// Define the function called test_amazon_emulator_round_trip - Purpose: Test amazon emulator round trip
fn test_amazon_emulator_round_trip() {
    // Leave when not asked - Purpose: Opt in only
    if !enabled() { return; }
    // Name a unique bucket - Purpose: Shared emulator
    let bucket = format!("lab-exercise-grader-{}", std::process::id());
    // Create it - Purpose: The emulator accepts unsigned requests
    assert_eq!(curl(&["-X", "PUT", &format!("http://127.0.0.1:5001/{bucket}")]), "200");
    // Run the round trip - Purpose: Dummy credentials only
    round_trip(&[("AWS_ENDPOINT", "http://127.0.0.1:5001"), ("AWS_ALLOW_HTTP", "true"), ("AWS_REGION", "us-east-1"), ("AWS_ACCESS_KEY_ID", "dummy"), ("AWS_SECRET_ACCESS_KEY", "dummy")], &format!("s3://{bucket}"), &|name, path| {
        // Upload - Purpose: Seed without the adapter
        assert_eq!(curl(&["-X", "PUT", "-H", "Content-Type: application/octet-stream", "--data-binary", &format!("@{}", path.display()), &format!("http://127.0.0.1:5001/{bucket}/{name}")]), "200");
    });
}

// Mark the next function as a test - Purpose: Azure form against Azurite
#[test]
// Define the function called test_azure_emulator_round_trip - Purpose: Test azure emulator round trip
fn test_azure_emulator_round_trip() {
    // Leave when not asked - Purpose: Opt in only
    if !enabled() { return; }
    // Name a unique container - Purpose: Shared emulator
    let container = format!("lab-exercise-grader-{}", std::process::id());
    // Create it - Purpose: With the development key
    assert_eq!(azure_container("PUT", &container), "201");
    // Set the emulator switch - Purpose: The public development account
    let environment = [("AZURE_STORAGE_USE_EMULATOR", "true")];
    // Run the round trip - Purpose: Seed through the program free adapter
    round_trip(&environment, &format!("abfss://{container}"), &|name, path| {
        // Seed with the same open library - Purpose: Azurite has no unsigned upload
        let store = object_store::azure::MicrosoftAzureBuilder::new().with_use_emulator(true).with_container_name(&container).build().unwrap();
        // Make a runtime - Purpose: The store is asynchronous
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        // Upload - Purpose: Seed
        runtime.block_on(object_store::ObjectStoreExt::put(&store, &object_store::path::Path::from(name), std::fs::read(path).unwrap().into())).unwrap();
    });
    // Remove the container - Purpose: Leave the emulator clean
    azure_container("DELETE", &container);
}

// Mark the next function as a test - Purpose: Google form reading against fake gcs server
#[test]
// Define the function called test_google_emulator_reads - Purpose: Test google emulator reads
fn test_google_emulator_reads() {
    // Leave when not asked - Purpose: Opt in only
    if !enabled() { return; }
    // Name a unique bucket - Purpose: Shared emulator
    let bucket = format!("lab-exercise-grader-{}", std::process::id());
    // Create it - Purpose: JSON interface of the emulator
    assert_eq!(curl(&["-X", "POST", "-H", "Content-Type: application/json", "--data-binary", &format!("{{\"name\":\"{bucket}\"}}"), "http://127.0.0.1:4443/storage/v1/b"]), "200");
    // Make local files - Purpose: Key and uploads
    let workspace = Workspace::new();
    // Loop block: upload the inputs - Purpose: Submission and rubric
    for name in ["work/split.py", "work/report.json", "rubric.json"] {
        // Upload - Purpose: Seed without the adapter
        assert_eq!(curl(&["-X", "POST", "--data-binary", &format!("@{}", workspace.path(name)), &format!("http://127.0.0.1:4443/upload/storage/v1/b/{bucket}/o?uploadType=media&name={name}")]), "200");
    }
    // Grade to a local output - Purpose: The emulator refuses the adapter's upload
    let (code, text) = run(&[("STORAGE_EMULATOR_HOST", "127.0.0.1:4443")], &["grade", "--submission", &format!("gs://{bucket}/work"), "--rubric", &format!("gs://{bucket}/rubric.json"), "--key", &workspace.path("private.key"), "--output", &workspace.path("result.json")]);
    // Expect success - Purpose: Reading and listing work
    assert_eq!(code, 0, "{text}");
}

// Mark the next function as a test - Purpose: A Google emulator address outside this computer is refused
#[test]
// Define the function called test_google_emulator_address_must_be_local - Purpose: Test google emulator address must be local
fn test_google_emulator_address_must_be_local() {
    // Name a remote emulator - Purpose: Credentials would be skipped
    let (code, text) = run(&[("STORAGE_EMULATOR_HOST", "example.invalid:80")], &["list", "--rubric", "gs://bucket/rubric.json"]);
    // Expect a refusal - Purpose: Exit code three
    assert!(code == 3 && text.contains("STORAGE_EMULATOR_HOST"), "{code} {text}");
}
