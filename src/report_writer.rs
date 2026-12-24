// Import the report types - Purpose: What gets written
use crate::comparison::{Group, Report};
// Import the error types - Purpose: Error documents
use crate::error_model::{error_model_kind_name, GateError};

// Define a function called report_writer_json with a report - Purpose: The machine readable form
pub fn report_writer_json(report: &Report) -> String {
    // Return pretty JSON with a final newline - Purpose: Field order is fixed by the structures
    format!("{}\n", serde_json::to_string_pretty(report).unwrap_or_default())
}

// Define a function called report_writer_slice_name with a column and a value - Purpose: Name a slice safely on one line
fn report_writer_slice_name(column: &Option<String>, value: &Option<String>) -> String {
    // Match the pair - Purpose: The whole set has neither
    match (column, value) {
        // Arm for a slice - Purpose: Escape control characters from the data
        (Some(column), Some(value)) => format!("{}={}", column.escape_debug(), value.escape_debug()),
        // Arm for the whole set - Purpose: Say so
        _ => "overall".to_string(),
    }
}

// Define a function called report_writer_group_line with a group - Purpose: One line of figures
fn report_writer_group_line(group: &Group) -> String {
    // Start with the count and flips - Purpose: Always known
    let mut line = format!("{}: count {}, flipped {}, flip_rate {}", report_writer_slice_name(&group.slice_column, &group.slice_value), group.count, group.flipped, group.flip_rate);
    // Loop block: add each optional figure - Purpose: Absent figures are left out
    for (name, value) in [("flip_rate_upper_bound", group.flip_rate_upper_bound), ("negative_flip_rate", group.negative_flip_rate), ("maximum_absolute_difference", group.maximum_absolute_difference), ("mean_absolute_difference", group.mean_absolute_difference)] {
        // Conditional block: add a measured figure - Purpose: Name and value
        if let Some(value) = value { line.push_str(&format!(", {name} {value}")); }
    }
    // Conditional block: mark a thin group - Purpose: Never silent
    if group.too_small { line.push_str(", too_small"); }
    // Return the line - Purpose: Hand it on
    line
}

// Define a function called report_writer_text with a report - Purpose: The form for people
pub fn report_writer_text(report: &Report) -> String {
    // Start with the verdict and the whole set - Purpose: The answer comes first
    let mut lines = vec![format!("verdict: {}", report.verdict), report_writer_group_line(&report.overall)];
    // Add each slice - Purpose: Sorted already
    lines.extend(report.slices.iter().map(report_writer_group_line));
    // Loop block: add each finding - Purpose: Say why the gate failed
    for finding in &report.findings {
        // Start with the kind and place - Purpose: Where it happened
        let mut line = format!("finding: {} {}", finding.kind, report_writer_slice_name(&finding.slice_column, &finding.slice_value));
        // Conditional block: add the measure and value - Purpose: What was seen
        if let (Some(measure), Some(value)) = (finding.measure, finding.value) { line.push_str(&format!(" {measure} {value}")); }
        // Conditional block: add the limit - Purpose: What was allowed
        if let Some(limit) = finding.limit { line.push_str(&format!(" limit {limit}")); }
        // Loop block: add each identifier - Purpose: Where to look
        for identifier in &finding.identifiers { line.push_str(&format!(" id={}", identifier.escape_debug())); }
        // Keep the line - Purpose: One per finding
        lines.push(line);
    }
    // Add each warning - Purpose: Said aloud
    lines.extend(report.warnings.iter().map(|warning| format!("warning: {} - {}", warning.kind, warning.message.escape_debug())));
    // Return the text with a final newline - Purpose: A well formed text file
    format!("{}\n", lines.join("\n"))
}

// Define a function called report_writer_error with an error and a form choice - Purpose: Write one error
pub fn report_writer_error(error: &GateError, as_json: bool) -> String {
    // Conditional block: the machine form - Purpose: Matches the error schema
    if as_json { return format!("{}\n", serde_json::json!({"error": {"kind": error_model_kind_name(error.kind), "message": error.message}})); }
    // Return the plain form - Purpose: For people
    format!("error: {}\n", error.message.escape_debug())
}
