// Import the budget - Purpose: Read limits
use crate::budget::{budget_parse, Budget, BUDGET_MAXIMUM_BYTES};
// Import the comparison - Purpose: The core
use crate::comparison::{comparison_run, Report};
// Import the errors - Purpose: Exit codes
use crate::error_model::{error_model_configuration, error_model_exit_code, error_model_location, Outcome};
// Import the tables - Purpose: Read inputs
use crate::prediction_table::{prediction_table_parse, prediction_table_parse_labels, TABLE_MAXIMUM_BYTES};
// Import the writers - Purpose: Produce output
use crate::report_writer::{report_writer_error, report_writer_json, report_writer_text};
// Import the storage door - Purpose: All file access goes through it
use crate::storage_adapter::StorageAdapter;
// Import the argument parser - Purpose: Flags and help text
use clap::{Args, Parser, Subcommand, ValueEnum};
// Import writing - Purpose: The two output streams
use std::io::Write;

// Derive the parser - Purpose: The program arguments
#[derive(Parser)]
// Describe the program - Purpose: Shown by help
#[command(name = "conversion_equivalence_gate", version, about = "Fail a build when a converted model changes more answers, or moves its numbers further, than a budget allows.")]
// Define the structure called Arguments - Purpose: Hold the chosen command
struct Arguments {
    // Mark the command field - Purpose: One of three commands
    #[command(subcommand)]
    // Field holding the command - Purpose: What to do
    command: Command,
}

// Derive the value choices - Purpose: The two output forms
#[derive(Clone, Copy, Default, PartialEq, ValueEnum)]
// Define the enumeration called Format - Purpose: Text for people, JSON for programs
enum Format {
    // Mark as the default - Purpose: People first
    #[default]
    // Variant for text - Purpose: Plain lines
    Text,
    // Variant for JSON - Purpose: Matches the schemas
    Json,
}

// Derive the shared arguments - Purpose: compare and slices read the same files
#[derive(Args)]
// Define the structure called Files - Purpose: The input and output locations
struct Files {
    // Declare the flag - Purpose: Predictions before conversion
    #[arg(long, help = "Predictions of the original model (CSV)")]
    // Field holding the location - Purpose: Original predictions
    original: String,
    // Declare the flag - Purpose: Predictions after conversion
    #[arg(long, help = "Predictions of the converted model (CSV)")]
    // Field holding the location - Purpose: Converted predictions
    converted: String,
    // Declare the flag - Purpose: Known right answers
    #[arg(long, help = "Known right answers (CSV with columns id and label)")]
    // Field holding the location - Purpose: Optional labels
    labels: Option<String>,
    // Declare the flag - Purpose: Choose the form
    #[arg(long, value_enum, default_value_t, help = "Output form")]
    // Field holding the form - Purpose: Text or JSON
    format: Format,
    // Declare the flag - Purpose: Write the report to a file
    #[arg(long, help = "Write the report here instead of the terminal")]
    // Field holding the location - Purpose: Optional output
    output: Option<String>,
}

// Derive the commands - Purpose: The three actions
#[derive(Subcommand)]
// Define the enumeration called Command - Purpose: Each with its flags
enum Command {
    // Describe the command - Purpose: Shown by help
    #[command(about = "Compare two prediction files against a budget")]
    // Name the variant - Purpose: One command
    Compare {
        // Include the shared files - Purpose: Inputs and output
        #[command(flatten)]
        // Field holding the files - Purpose: Shared with slices
        files: Files,
        // Declare the flag - Purpose: The limits
        #[arg(long, help = "Budget file (JSON)")]
        // Field holding the location - Purpose: Budget file
        budget: String,
    },
    // Describe the command - Purpose: Shown by help
    #[command(about = "Report flips per slice without gating")]
    // Name the variant - Purpose: One command
    Slices {
        // Include the shared files - Purpose: Inputs and output
        #[command(flatten)]
        // Field holding the files - Purpose: Shared with compare
        files: Files,
        // Declare the flag with its whole-word spelling - Purpose: May repeat
        #[arg(long = "slice_column", required = true, help = "Column of the original file that defines slices; may repeat")]
        // Field holding the columns - Purpose: Define the slices
        slice_column: Vec<String>,
    },
    // Describe the command - Purpose: Shown by help
    #[command(about = "Check that a budget file is valid")]
    // Name the variant - Purpose: One command
    #[command(name = "check_schema")]
    // Variant for checking - Purpose: Test a budget before a build uses it
    CheckSchema {
        // Declare the flag - Purpose: The file to check
        #[arg(long, help = "Budget file (JSON)")]
        // Field holding the location - Purpose: Budget file
        budget: String,
        // Declare the flag - Purpose: Choose the form
        #[arg(long, value_enum, default_value_t, help = "Output form")]
        // Field holding the form - Purpose: Text or JSON
        format: Format,
    },
}

// Define a function called command_line_refuse_overwrite with the output and the inputs - Purpose: A report must never destroy an input
fn command_line_refuse_overwrite(output: &str, inputs: &[&str]) -> Outcome<()> {
    // Resolve a local name to its real file - Purpose: Two spellings may name one file
    let real = |name: &str| std::fs::canonicalize(name).ok();
    // Conditional block: refuse the same name or the same file - Purpose: Protect the inputs
    if inputs.iter().any(|input| *input == output || (real(output).is_some() && real(input) == real(output))) { return Err(error_model_configuration("the output location is one of the inputs")); }
    // Report success - Purpose: Safe to write
    Ok(())
}

// Define a function called command_line_compare with files, a budget and storage - Purpose: Read the tables and compare them
fn command_line_compare(files: &Files, budget: &Budget, storage: &dyn StorageAdapter) -> Outcome<Report> {
    // Read and parse the original - Purpose: Left side
    let original = prediction_table_parse(&storage.storage_adapter_read_bytes(&files.original, TABLE_MAXIMUM_BYTES)?, "original")?;
    // Read and parse the converted - Purpose: Right side
    let converted = prediction_table_parse(&storage.storage_adapter_read_bytes(&files.converted, TABLE_MAXIMUM_BYTES)?, "converted")?;
    // Read and parse the labels when named - Purpose: Known answers
    let labels = files.labels.as_ref().map(|location| prediction_table_parse_labels(&storage.storage_adapter_read_bytes(location, TABLE_MAXIMUM_BYTES)?, "labels")).transpose()?;
    // Compare - Purpose: The core decides
    comparison_run(&original, &converted, labels.as_ref(), budget)
}

// Define a function called command_line_deliver with a report, files, storage and the terminal - Purpose: Write the report and choose the exit code
fn command_line_deliver(report: &Report, files: &Files, storage: &dyn StorageAdapter, standard_output: &mut dyn Write) -> Outcome<i32> {
    // Render the chosen form - Purpose: Text or JSON
    let text = if files.format == Format::Json { report_writer_json(report) } else { report_writer_text(report) };
    // Conditional block: write to the named location or the terminal - Purpose: One destination
    match &files.output {
        // Arm for a location - Purpose: Through the storage door
        Some(location) => storage.storage_adapter_write_bytes(location, text.as_bytes())?,
        // Arm for the terminal - Purpose: A closed pipe is an output failure
        None => standard_output.write_all(text.as_bytes()).map_err(|_| error_model_location("cannot write to standard output"))?,
    }
    // Return zero or one - Purpose: A finding fails the build
    Ok(i32::from(!report.findings.is_empty()))
}

// Define a function called command_line_run with the command, storage and the terminal - Purpose: Carry out one command
fn command_line_run(command: &Command, storage: &dyn StorageAdapter, standard_output: &mut dyn Write) -> Outcome<i32> {
    // Match the command - Purpose: Three actions
    match command {
        // Arm for compare - Purpose: Gate against the budget
        Command::Compare { files, budget } => {
            // Conditional block: protect the inputs - Purpose: Check before any work
            if let Some(output) = &files.output { command_line_refuse_overwrite(output, &[&files.original, &files.converted, budget, files.labels.as_deref().unwrap_or("")])?; }
            // Read the budget first - Purpose: Fail early on bad limits
            let limits = budget_parse(&storage.storage_adapter_read_bytes(budget, BUDGET_MAXIMUM_BYTES)?)?;
            // Compare and deliver - Purpose: Report and exit code
            command_line_deliver(&command_line_compare(files, &limits, storage)?, files, storage, standard_output)
        }
        // Arm for slices - Purpose: Report only
        Command::Slices { files, slice_column } => {
            // Conditional block: protect the inputs - Purpose: Check before any work
            if let Some(output) = &files.output { command_line_refuse_overwrite(output, &[&files.original, &files.converted, files.labels.as_deref().unwrap_or("")])?; }
            // Build a budget with no limits - Purpose: Only the slice columns matter
            let none = Budget { slice_columns: slice_column.clone(), sample_is_sealed: true, ..Budget::default() };
            // Compare - Purpose: Same core
            let mut report = command_line_compare(files, &none, storage)?;
            // Conditional block: nothing was gated - Purpose: Never claim the budget was met
            if report.findings.is_empty() { report.verdict = "report_only"; }
            // Deliver - Purpose: Report and exit code
            command_line_deliver(&report, files, storage, standard_output)
        }
        // Arm for checking a budget - Purpose: Validate only
        Command::CheckSchema { budget, format } => {
            // Parse the budget - Purpose: Every rule applies
            budget_parse(&storage.storage_adapter_read_bytes(budget, BUDGET_MAXIMUM_BYTES)?)?;
            // Choose the wording - Purpose: Text or JSON
            let text = if *format == Format::Json { "{\"valid\":true}\n" } else { "the budget is valid\n" };
            // Write it - Purpose: Say so
            standard_output.write_all(text.as_bytes()).map_err(|_| error_model_location("cannot write to standard output"))?;
            // Return success - Purpose: Exit zero
            Ok(0)
        }
    }
}

// Define a function called command_line_execute with arguments, storage and both streams - Purpose: Turn one command line into an exit code
pub fn command_line_execute(arguments: &[String], storage: &dyn StorageAdapter, standard_output: &mut dyn Write, standard_error: &mut dyn Write) -> i32 {
    // Parse the arguments - Purpose: Help and mistakes are handled here
    let parsed = match Arguments::try_parse_from(arguments) {
        // Arm for good arguments - Purpose: Continue
        Ok(parsed) => parsed,
        // Arm for help, version and mistakes - Purpose: Exit zero or two
        Err(error) => {
            // Choose the stream and code - Purpose: Help is not a failure
            let (stream, code): (&mut dyn Write, i32) = if error.use_stderr() { (standard_error, 2) } else { (standard_output, 0) };
            // Write the message - Purpose: Best effort
            let _ = write!(stream, "{error}");
            // Return the code - Purpose: Done
            return code;
        }
    };
    // Note the chosen form - Purpose: Errors follow it
    let as_json = match &parsed.command { Command::Compare { files, .. } | Command::Slices { files, .. } => files.format == Format::Json, Command::CheckSchema { format, .. } => *format == Format::Json };
    // Run the command and report a failure - Purpose: One place maps errors to codes
    command_line_run(&parsed.command, storage, standard_output).unwrap_or_else(|error| {
        // Write the error - Purpose: Best effort
        let _ = standard_error.write_all(report_writer_error(&error, as_json).as_bytes());
        // Return its code - Purpose: Two, three or four
        error_model_exit_code(error.kind)
    })
}
