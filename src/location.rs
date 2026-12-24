// Import the error helper - Purpose: Report unusable locations
use crate::error_model::{error_model_location, Outcome};

// Derive comparing and printing - Purpose: The adapter branches on it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// Define the enumeration called LocationPlatform - Purpose: Name every place a file can live
pub enum LocationPlatform {
    // Variant for plain paths - Purpose: The open source software path
    Local,
    // Variant for gs addresses - Purpose: Google Cloud Storage
    GoogleCloud,
    // Variant for s3 addresses - Purpose: Amazon Simple Storage Service
    AmazonWebServices,
    // Variant for abfss addresses - Purpose: Azure Blob Storage
    MicrosoftAzure,
}

// Derive comparing and printing - Purpose: Tests inspect the parts
#[derive(Clone, Debug, PartialEq, Eq)]
// Define the structure called ParsedLocation - Purpose: The parts of one address
pub struct ParsedLocation {
    // Field holding the platform - Purpose: Choose the store
    pub platform: LocationPlatform,
    // Field holding the bucket or container - Purpose: Empty for local paths
    pub container: String,
    // Field holding the Azure account - Purpose: Empty unless the address names it
    pub account: String,
    // Field holding the object path or the local path - Purpose: What to read
    pub path: String,
}

// Define a function called location_parse with a text - Purpose: Decide which platform an address names and split it
pub fn location_parse(text: &str) -> Outcome<ParsedLocation> {
    // Conditional block: refuse an empty address - Purpose: Never guess
    if text.is_empty() { return Err(error_model_location("a location must not be empty")); }
    // List the cloud schemes - Purpose: The three clouds of the Portability Commandment
    let schemes = [("gs://", LocationPlatform::GoogleCloud), ("s3://", LocationPlatform::AmazonWebServices), ("abfss://", LocationPlatform::MicrosoftAzure)];
    // Find the scheme used - Purpose: Everything else is a local path
    let Some((platform, rest)) = schemes.iter().find_map(|(scheme, platform)| text.strip_prefix(scheme).map(|rest| (*platform, rest))) else { return Ok(ParsedLocation { platform: LocationPlatform::Local, container: String::new(), account: String::new(), path: text.to_string() }) };
    // Build the refusal used below - Purpose: One clear message
    let refuse = || error_model_location(format!("the location {text} is not a usable object address"));
    // Split the container from the object path - Purpose: An object must be named
    let (authority, path) = rest.split_once('/').ok_or_else(refuse)?;
    // Split an Azure account from the container - Purpose: The documented abfss form
    let (container, account) = match authority.split_once('@') {
        // Arm for an Azure account host - Purpose: Only the standard host is accepted
        Some((container, host)) if platform == LocationPlatform::MicrosoftAzure => (container, host.strip_suffix(".dfs.core.windows.net").filter(|account| !account.is_empty() && !account.contains('.')).ok_or_else(refuse)?),
        // Arm for a user name elsewhere - Purpose: Never accept it
        Some(_) => return Err(refuse()),
        // Arm for a plain container - Purpose: The account comes from the environment
        None => (authority, ""),
    };
    // Conditional block: the container is plain - Purpose: No ports or odd characters
    if container.is_empty() || container.contains([':', '\\']) { return Err(refuse()); }
    // Conditional block: no empty or dotted segment - Purpose: A path must never climb out
    if path.split('/').any(|segment| segment.is_empty() || matches!(segment.to_ascii_lowercase().as_str(), "." | ".." | "%2e" | "%2e%2e" | ".%2e" | "%2e.")) { return Err(refuse()); }
    // Return the parts - Purpose: Hand them to the adapter
    Ok(ParsedLocation { platform, container: container.to_string(), account: account.to_string(), path: path.to_string() })
}
