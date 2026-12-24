// Declare the budget module - Purpose: The limits file
pub mod budget;
// Declare the command line module - Purpose: Arguments to work to exit code
pub mod command_line;
// Declare the comparison module - Purpose: The core decisions
pub mod comparison;
// Declare the error module - Purpose: Failures and their exit codes
pub mod error_model;
// Declare the location module - Purpose: The four address forms
pub mod location;
// Declare the table module - Purpose: Read prediction files
pub mod prediction_table;
// Declare the report module - Purpose: Text and JSON output
pub mod report_writer;
// Declare the statistics module - Purpose: The exact upper bound
pub mod statistics;
// Declare the storage module - Purpose: The one door to stored files
pub mod storage_adapter;
// Declare the strict checking module - Purpose: Refuse repeated keys
pub mod strict_json_checking;
// Declare the cloud module only with its feature - Purpose: The default build has no network code
#[cfg(feature = "cloud_storage")]
// Declare the cloud module - Purpose: Read and write cloud addresses
pub mod cloud_storage;
