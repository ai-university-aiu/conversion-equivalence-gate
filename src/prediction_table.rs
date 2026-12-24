// Import the error helpers - Purpose: Report bad tables
use crate::error_model::{error_model_configuration, Outcome};
// Import the ordered map - Purpose: Rows are visited in identifier order
use std::collections::{BTreeMap, BTreeSet};

// Name the size limit of a table file - Purpose: Bound memory use
pub const TABLE_MAXIMUM_BYTES: u64 = 256 << 20;
// Name the row limit - Purpose: Bound memory use
pub const TABLE_MAXIMUM_ROWS: usize = 2_000_000;
// Name the column limit - Purpose: Bound memory use
pub const TABLE_MAXIMUM_COLUMNS: usize = 1024;
// Name the cell limit - Purpose: Bound memory use
pub const TABLE_MAXIMUM_CELL_BYTES: usize = 4096;

// Derive the usual traits - Purpose: Forms are compared between files
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// Define the enumeration called OutputForm - Purpose: The three ways a model answer is written
pub enum OutputForm {
    // Variant for a predicted_label column - Purpose: The model already decided
    Label,
    // Variant for one score column - Purpose: A two-way model
    SingleScore,
    // Variant for score columns per class - Purpose: A many-way model
    ClassScores,
}

// Derive cloning and printing - Purpose: Tests may inspect tables
#[derive(Clone, Debug)]
// Define the structure called Row - Purpose: One example of one model
pub struct Row {
    // Field holding the label - Purpose: Used by the label form only
    pub label: String,
    // Field holding the scores - Purpose: In class order
    pub scores: Vec<f64>,
    // Field holding the other cells - Purpose: In attribute column order
    pub attributes: Vec<String>,
}

// Derive cloning and printing - Purpose: Tests may inspect tables
#[derive(Clone, Debug)]
// Define the structure called PredictionTable - Purpose: One predictions file
pub struct PredictionTable {
    // Field holding the form - Purpose: Chooses the decision rule
    pub form: OutputForm,
    // Field holding the class names - Purpose: In file order
    pub classes: Vec<String>,
    // Field holding the attribute names - Purpose: Candidate slice columns
    pub attribute_names: Vec<String>,
    // Field holding the rows - Purpose: By identifier
    pub rows: BTreeMap<String, Row>,
}

// Define a function called prediction_table_records with bytes and a name - Purpose: Read the header and every row under the size limits
fn prediction_table_records(bytes: &[u8], name: &str) -> Outcome<(Vec<String>, Vec<csv::StringRecord>)> {
    // Conditional block: refuse a huge file - Purpose: Bound memory use
    if bytes.len() as u64 > TABLE_MAXIMUM_BYTES { return Err(error_model_configuration(format!("the {name} file is larger than 256 mebibytes"))); }
    // Create the reader - Purpose: It refuses rows of the wrong width
    let mut reader = csv::ReaderBuilder::new().from_reader(bytes);
    // Read the header - Purpose: Column names decide the form
    let header: Vec<String> = reader.headers().map_err(|_| error_model_configuration(format!("the {name} file has no readable UTF-8 header")))?.iter().map(|cell| cell.trim_start_matches('\u{feff}').to_string()).collect();
    // Conditional block: bound the column count - Purpose: Bound memory use
    if header.len() > TABLE_MAXIMUM_COLUMNS { return Err(error_model_configuration(format!("the {name} file has more than 1024 columns"))); }
    // Conditional block: column names are distinct - Purpose: A repeat is ambiguous
    if header.iter().collect::<BTreeSet<_>>().len() != header.len() { return Err(error_model_configuration(format!("the {name} file repeats a column name"))); }
    // Create the row list - Purpose: Collect every record
    let mut records = Vec::new();
    // Loop block: read and check each record - Purpose: Stop at the first bad row
    for record in reader.records() {
        // Unwrap the record - Purpose: Name the line without copying its content
        let record = record.map_err(|error| error_model_configuration(format!("the {name} file has a bad row near line {}", error.position().map_or(0, |position| position.line()))))?;
        // Conditional block: bound each cell - Purpose: Bound memory use
        if record.iter().any(|cell| cell.len() > TABLE_MAXIMUM_CELL_BYTES) { return Err(error_model_configuration(format!("the {name} file has a cell longer than 4096 bytes"))); }
        // Conditional block: bound the row count - Purpose: Bound memory use
        if records.len() >= TABLE_MAXIMUM_ROWS { return Err(error_model_configuration(format!("the {name} file has more than 2000000 rows"))); }
        // Keep the record - Purpose: Hand it on
        records.push(record);
    }
    // Conditional block: there is at least one row - Purpose: An empty comparison proves nothing
    if records.is_empty() { return Err(error_model_configuration(format!("the {name} file has no rows"))); }
    // Return both - Purpose: Header and rows
    Ok((header, records))
}

// Define a function called prediction_table_column with a header, a column and a name - Purpose: Find a required column
fn prediction_table_column(header: &[String], column: &str, name: &str) -> Outcome<usize> {
    // Return the position or an error - Purpose: Name the missing column
    header.iter().position(|cell| cell == column).ok_or_else(|| error_model_configuration(format!("the {name} file has no column named {column}")))
}

// Define a function called prediction_table_parse with bytes and a name - Purpose: Turn one predictions file into rows
pub fn prediction_table_parse(bytes: &[u8], name: &str) -> Outcome<PredictionTable> {
    // Read the records - Purpose: Limits are applied there
    let (header, records) = prediction_table_records(bytes, name)?;
    // Find the identifier column - Purpose: Rows are joined by it
    let identifier = prediction_table_column(&header, "id", name)?;
    // Find the output columns of each form - Purpose: Exactly one form is allowed
    let labels: Vec<usize> = (0..header.len()).filter(|&at| header[at] == "predicted_label").collect();
    // Find a single score column - Purpose: The two-way form
    let single: Vec<usize> = (0..header.len()).filter(|&at| header[at] == "score").collect();
    // Find class score columns - Purpose: The many-way form
    let class_columns: Vec<usize> = (0..header.len()).filter(|&at| header[at].strip_prefix("score_").is_some_and(|class| !class.is_empty())).collect();
    // Choose the form - Purpose: Refuse none or a mixture
    let (form, outputs) = match (labels.len(), single.len(), class_columns.len()) {
        // Arm for labels - Purpose: One column
        (1, 0, 0) => (OutputForm::Label, labels),
        // Arm for one score - Purpose: One column
        (0, 1, 0) => (OutputForm::SingleScore, single),
        // Arm for class scores - Purpose: Two or more columns
        (0, 0, 2..) => (OutputForm::ClassScores, class_columns),
        // Arm for anything else - Purpose: Never guess
        _ => return Err(error_model_configuration(format!("the {name} file needs exactly one of: a predicted_label column, a score column, or two or more score_NAME columns"))),
    };
    // Name the classes - Purpose: Only class score files have them
    let classes = if form == OutputForm::ClassScores { outputs.iter().map(|&at| header[at]["score_".len()..].to_string()).collect() } else { Vec::new() };
    // List the attribute columns - Purpose: Everything that is neither identifier nor output
    let attributes: Vec<usize> = (0..header.len()).filter(|at| *at != identifier && !outputs.contains(at)).collect();
    // Create the row map - Purpose: Ordered by identifier
    let mut rows = BTreeMap::new();
    // Loop block: convert each record into a row - Purpose: One example, one row
    for record in records {
        // Read the identifier - Purpose: The join key
        let key = record[identifier].to_string();
        // Conditional block: the identifier is present - Purpose: A blank cannot be joined
        if key.is_empty() { return Err(error_model_configuration(format!("the {name} file has an empty id"))); }
        // Read the label - Purpose: Label form only
        let label = if form == OutputForm::Label { record[outputs[0]].to_string() } else { String::new() };
        // Conditional block: a predicted label is present - Purpose: A blank is not an answer
        if form == OutputForm::Label && label.is_empty() { return Err(error_model_configuration(format!("the {name} file has an empty predicted_label for id {key}"))); }
        // Read the scores - Purpose: Words are refused and non-finite numbers kept for the findings
        let scores = if form == OutputForm::Label { Vec::new() } else { outputs.iter().map(|&at| record[at].trim().parse::<f64>().map_err(|_| error_model_configuration(format!("the {name} file has a score that is not a number for id {key}")))).collect::<Outcome<Vec<f64>>>()? };
        // Build the row - Purpose: Keep the attributes for slicing
        let row = Row { label, scores, attributes: attributes.iter().map(|&at| record[at].to_string()).collect() };
        // Conditional block: identifiers are unique - Purpose: A repeat is ambiguous
        if rows.insert(key.clone(), row).is_some() { return Err(error_model_configuration(format!("the {name} file repeats the id {key}"))); }
    }
    // Return the table - Purpose: Ready to compare
    Ok(PredictionTable { form, classes, attribute_names: attributes.iter().map(|&at| header[at].clone()).collect(), rows })
}

// Define a function called prediction_table_parse_labels with bytes and a name - Purpose: Read the known right answers
pub fn prediction_table_parse_labels(bytes: &[u8], name: &str) -> Outcome<BTreeMap<String, String>> {
    // Read the records - Purpose: Limits are applied there
    let (header, records) = prediction_table_records(bytes, name)?;
    // Find both columns - Purpose: Identifier and answer
    let (identifier, label) = (prediction_table_column(&header, "id", name)?, prediction_table_column(&header, "label", name)?);
    // Create the map - Purpose: Identifier to answer
    let mut labels = BTreeMap::new();
    // Loop block: add each record - Purpose: Refuse repeats and blanks
    for record in records {
        // Conditional block: both cells are present - Purpose: A blank cannot be judged
        if record[identifier].is_empty() || record[label].is_empty() { return Err(error_model_configuration(format!("the {name} file has an empty id or label"))); }
        // Conditional block: identifiers are unique - Purpose: A repeat is ambiguous
        if labels.insert(record[identifier].to_string(), record[label].to_string()).is_some() { return Err(error_model_configuration(format!("the {name} file repeats the id {}", &record[identifier]))); }
    }
    // Return the labels - Purpose: Ready to compare
    Ok(labels)
}
