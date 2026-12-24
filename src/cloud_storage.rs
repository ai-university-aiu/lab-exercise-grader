// Import the error helpers - Purpose: Every failure is an unreadable location
use crate::error_model::{error_model_input, Failure, Outcome};
// Import the local adapter and the trait - Purpose: Local paths keep their exact behavior
use crate::storage_adapter::{Entry, LocalStorage, StorageAdapter};
// Import the stream helper - Purpose: Walk a listing
use futures::TryStreamExt;
// Import the store interface - Purpose: One open source interface for three platforms
use object_store::{path::Path, ObjectStore, ObjectStoreExt};
// Import Arc - Purpose: Share a store
use std::sync::Arc;

// Derive comparison - Purpose: Containment compares platforms
#[derive(PartialEq, Eq, Debug)]
// Define the enumeration called Platform - Purpose: The three clouds
pub enum Platform {
    // Google Cloud Storage - Purpose: The gs form
    Google,
    // Amazon storage - Purpose: The s3 form
    Amazon,
    // Microsoft Azure storage - Purpose: The abfss form
    Azure,
}

// Define the structure called CloudLocation - Purpose: A parsed cloud address
pub struct CloudLocation {
    // The platform - Purpose: Which cloud
    pub platform: Platform,
    // The bucket or container - Purpose: Where
    pub container: String,
    // The Azure account, or empty - Purpose: Only Azure names one
    pub account: String,
    // The object path without outer slashes - Purpose: May be empty
    pub path: String,
}

// Define the trait called CloudStoreFactory - Purpose: The seam where tests replace the real platform
pub trait CloudStoreFactory {
    // Declare opening a store - Purpose: Turn a location into its store
    fn cloud_storage_open_store(&self, location: &CloudLocation) -> Outcome<Arc<dyn ObjectStore>>;
}

// Define a function called cloud_storage_parse with an address - Purpose: Read a cloud address, or none for a local path
pub fn cloud_storage_parse(address: &str) -> Outcome<Option<CloudLocation>> {
    // Conditional block: no scheme means a local path - Purpose: Leave it to the local adapter
    let Some((scheme, rest)) = address.split_once("://") else { return Ok(None) };
    // Make the refusal - Purpose: One message shape
    let bad = || error_model_input(format!("{address} is not a usable gs://, s3:// or abfss:// location"));
    // Choose the platform - Purpose: Only three are known
    let platform = match scheme { "gs" => Platform::Google, "s3" => Platform::Amazon, "abfss" => Platform::Azure, _ => return Err(bad()) };
    // Split the container from the path - Purpose: First slash
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    // Split an Azure authority - Purpose: container at account
    let (container, account) = match authority.split_once('@') {
        // With an account host - Purpose: Take its first label
        Some((container, host)) if platform == Platform::Azure => (container, host.split('.').next().unwrap_or("")),
        // Without one - Purpose: The whole authority
        _ => (authority, ""),
    };
    // Drop one trailing slash - Purpose: Folders may end in one
    let path = path.strip_suffix('/').unwrap_or(path);
    // Conditional block: refuse empty containers and odd segments - Purpose: Never guess
    if container.is_empty() || (!path.is_empty() && path.split('/').any(|part| part.is_empty() || part == "." || part == "..")) { return Err(bad()); }
    // Return the location - Purpose: Done
    Ok(Some(CloudLocation { platform, container: container.to_string(), account: account.to_string(), path: path.to_string() }))
}

// Define the structure called EnvironmentStoreFactory - Purpose: Real stores using each platform's standard settings
struct EnvironmentStoreFactory;

// Define a function called cloud_storage_google with a bucket - Purpose: Google needs care for its emulator switch
fn cloud_storage_google(bucket: &str) -> Result<object_store::gcp::GoogleCloudStorage, object_store::Error> {
    // Start from the standard settings - Purpose: Normal credential search
    let mut builder = object_store::gcp::GoogleCloudStorageBuilder::from_env().with_bucket_name(bucket);
    // Read the emulator switch - Purpose: Testing without a cloud
    let emulator = std::env::var("STORAGE_EMULATOR_HOST").unwrap_or_default();
    // Conditional block: use the emulator when named - Purpose: No real credential is sent
    if !emulator.trim().is_empty() {
        // Drop any scheme - Purpose: Keep host and port
        let host = emulator.trim().trim_start_matches("http://").trim_end_matches('/');
        // Conditional block: only this computer is allowed - Purpose: Skipping credentials elsewhere is unsafe
        if !matches!(host.rsplit_once(':').map_or(host, |parts| parts.0), "127.0.0.1" | "localhost" | "[::1]") { return Err(object_store::Error::Generic { store: "GCS", source: "STORAGE_EMULATOR_HOST must name this computer".into() }); }
        // Build the placeholder credential - Purpose: The emulator checks none
        let placeholder = Arc::new(object_store::StaticCredentialProvider::new(object_store::gcp::GcpCredential { bearer: "local-emulator-placeholder".to_string() }));
        // Point at the emulator - Purpose: Unsigned plain requests
        builder = builder.with_base_url(&format!("http://{host}")).with_skip_signature(true).with_credentials(placeholder).with_client_options(object_store::ClientOptions::new().with_allow_http(true));
    }
    // Build the store - Purpose: Done
    builder.build()
}

// Implement the real factory - Purpose: One builder for each platform
impl CloudStoreFactory for EnvironmentStoreFactory {
    // Define opening - Purpose: Never print credentials
    fn cloud_storage_open_store(&self, location: &CloudLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Build by platform - Purpose: Standard environment settings
        let built: Result<Arc<dyn ObjectStore>, object_store::Error> = match location.platform {
            // Google - Purpose: With the emulator guard
            Platform::Google => cloud_storage_google(&location.container).map(|store| Arc::new(store) as Arc<dyn ObjectStore>),
            // Amazon - Purpose: Standard settings
            Platform::Amazon => object_store::aws::AmazonS3Builder::from_env().with_bucket_name(&location.container).build().map(|store| Arc::new(store) as Arc<dyn ObjectStore>),
            // Azure - Purpose: Account from the address or the settings
            Platform::Azure => {
                // Start from the standard settings - Purpose: Normal credential search
                let mut builder = object_store::azure::MicrosoftAzureBuilder::from_env().with_container_name(&location.container);
                // Conditional block: the address may name the account - Purpose: It wins
                if !location.account.is_empty() { builder = builder.with_account(&location.account); }
                // Build - Purpose: Done
                builder.build().map(|store| Arc::new(store) as Arc<dyn ObjectStore>)
            }
        };
        // Report a set up failure - Purpose: The library message names the setting, not the secret
        built.map_err(|error| error_model_input(format!("the cloud store for {} could not be set up: {error}", location.container)))
    }
}

// Define the structure called CloudStorage - Purpose: Local and cloud locations behind one adapter
pub struct CloudStorage {
    // The store factory - Purpose: Real or fake
    factory: Box<dyn CloudStoreFactory>,
}

// Define a function called cloud_storage_failure with an address and an error - Purpose: One message shape
fn cloud_storage_failure(address: &str, error: impl std::fmt::Display) -> Failure {
    // Return the input failure - Purpose: Exit code three
    error_model_input(format!("cannot use {address}: {error}"))
}

// Define a function called cloud_storage_wait with a future - Purpose: Run one asynchronous step to its end
fn cloud_storage_wait<T>(future: impl std::future::Future<Output = Outcome<T>>) -> Outcome<T> {
    // Build a small runtime and wait - Purpose: The program is otherwise synchronous
    tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|error| error_model_input(error.to_string()))?.block_on(future)
}

// Implement the constructors and helpers - Purpose: Build and open
impl CloudStorage {
    // Define a function called cloud_storage_new with a factory - Purpose: Tests supply a fake
    pub fn cloud_storage_new(factory: Box<dyn CloudStoreFactory>) -> CloudStorage {
        // Keep the factory - Purpose: Used on demand
        CloudStorage { factory }
    }

    // Define a function called cloud_storage_from_environment - Purpose: The program uses real stores
    pub fn cloud_storage_from_environment() -> CloudStorage {
        // Use the real factory - Purpose: Standard settings
        CloudStorage::cloud_storage_new(Box::new(EnvironmentStoreFactory))
    }

    // Define a function called cloud_storage_open with a location - Purpose: Store plus object path
    fn cloud_storage_open(&self, address: &str, location: &CloudLocation) -> Outcome<(Arc<dyn ObjectStore>, Path)> {
        // Open and parse the path - Purpose: Refuse paths the store cannot hold
        Ok((self.factory.cloud_storage_open_store(location)?, Path::parse(&location.path).map_err(|error| cloud_storage_failure(address, error))?))
    }
}

// Implement the adapter - Purpose: The core sees no difference
impl StorageAdapter for CloudStorage {
    // Define listing - Purpose: One object, or everything below a folder
    fn storage_adapter_list(&self, root: &str, maximum_entries: usize) -> Outcome<Vec<Entry>> {
        // Conditional block: local paths stay local - Purpose: Same link rules
        let Some(location) = cloud_storage_parse(root)? else { return LocalStorage.storage_adapter_list(root, maximum_entries) };
        // Open the store - Purpose: With the parsed path
        let (store, path) = self.cloud_storage_open(root, &location)?;
        // Run the listing - Purpose: Asynchronous work
        cloud_storage_wait(async {
            // Start the listing - Purpose: Whole segments only
            let mut stream = store.list(Some(&path));
            // Start the found objects - Purpose: Collect them
            let mut found = Vec::new();
            // Loop block: take each object - Purpose: Stop past the limit
            while let Some(meta) = stream.try_next().await.map_err(|error| cloud_storage_failure(root, error))? {
                // Conditional block: too many objects stop the run - Purpose: Bounded work
                if found.len() >= maximum_entries { return Err(cloud_storage_failure(root, format!("more than {maximum_entries} objects"))); }
                // Cut the folder part off - Purpose: Relative path
                let full = meta.location.as_ref();
                // Take what follows the root - Purpose: Below the folder
                let relative = full.strip_prefix(location.path.as_str()).unwrap_or(full).trim_start_matches('/').to_string();
                // Skip a folder marker - Purpose: It is not a file
                if relative.is_empty() || full == location.path { continue; }
                // Keep the entry - Purpose: With a readable address
                found.push(Entry { location: format!("{}/{relative}", root.trim_end_matches('/')), relative });
            }
            // Conditional block: with nothing below it, the root may be one object - Purpose: A single file submission
            if found.is_empty() && !location.path.is_empty() && store.head(&path).await.is_ok() {
                // Keep the one entry - Purpose: Its name is its relative path
                found.push(Entry { relative: path.filename().unwrap_or_default().to_string(), location: root.to_string() });
            }
            // Sort by relative path - Purpose: Same order everywhere
            found.sort_by(|left, right| left.relative.cmp(&right.relative));
            // Return the objects - Purpose: Done
            Ok(found)
        })
    }
    // Define reading - Purpose: A bounded download
    fn storage_adapter_read(&self, address: &str, limit: usize) -> Outcome<Vec<u8>> {
        // Conditional block: local paths stay local - Purpose: Same rules
        let Some(location) = cloud_storage_parse(address)? else { return LocalStorage.storage_adapter_read(address, limit) };
        // Open the store - Purpose: With the parsed path
        let (store, path) = self.cloud_storage_open(address, &location)?;
        // Run the download - Purpose: Asynchronous work
        cloud_storage_wait(async {
            // Ask for the object - Purpose: Size arrives before the bytes
            let answer = store.get(&path).await.map_err(|error| cloud_storage_failure(address, error))?;
            // Conditional block: refuse before downloading - Purpose: Bounded memory
            if answer.meta.size > limit as u64 { return Err(cloud_storage_failure(address, format!("it is larger than {limit} bytes"))); }
            // Fetch the bytes - Purpose: Done
            Ok(answer.bytes().await.map_err(|error| cloud_storage_failure(address, error))?.to_vec())
        })
    }
    // Define writing - Purpose: One upload
    fn storage_adapter_write(&self, address: &str, bytes: &[u8]) -> Outcome<()> {
        // Conditional block: local paths stay local - Purpose: Same rules
        let Some(location) = cloud_storage_parse(address)? else { return LocalStorage.storage_adapter_write(address, bytes) };
        // Open the store - Purpose: With the parsed path
        let (store, path) = self.cloud_storage_open(address, &location)?;
        // Upload - Purpose: Asynchronous work
        cloud_storage_wait(async { store.put(&path, bytes.to_vec().into()).await.map(|_| ()).map_err(|error| cloud_storage_failure(address, error)) })
    }
    // Define containment - Purpose: Whole segments in the same container
    fn storage_adapter_lies_inside(&self, inner: &str, outer: &str) -> bool {
        // Parse both - Purpose: A malformed address is refused later when read
        match (cloud_storage_parse(inner), cloud_storage_parse(outer)) {
            // Two local paths - Purpose: Local rule
            (Ok(None), Ok(None)) => LocalStorage.storage_adapter_lies_inside(inner, outer),
            // Two cloud addresses - Purpose: Compare parts
            (Ok(Some(first)), Ok(Some(second))) => first.platform == second.platform && first.container == second.container && (first.account == second.account || first.account.is_empty() || second.account.is_empty()) && (second.path.is_empty() || first.path == second.path || first.path.starts_with(&format!("{}/", second.path))),
            // A mix - Purpose: Never inside each other
            _ => false,
        }
    }
}
