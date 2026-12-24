// Import the error helpers - Purpose: Report bad budgets
use crate::error_model::{error_model_configuration, Outcome};
// Import the repeated key check - Purpose: Refuse ambiguous files
use crate::strict_json_checking::strict_json_checking_check_bytes;

// Name the size limit of a budget - Purpose: One mebibyte is far more than any budget needs
pub const BUDGET_MAXIMUM_BYTES: u64 = 1 << 20;

// Derive the usual traits - Purpose: Read the rule by its whole-word name
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize)]
// Spell the variants in snake case - Purpose: Match the documented words
#[serde(rename_all = "snake_case")]
// Define the enumeration called TieRule - Purpose: Say how a tie for the top score is settled
pub enum TieRule {
    // Mark as the default - Purpose: Used when the budget is silent
    #[default]
    // Variant taking the first class column - Purpose: A common library behavior
    FirstColumn,
    // Variant taking the last class column - Purpose: The other common behavior
    LastColumn,
    // Variant counting any tie as a flip - Purpose: The cautious choice
    TieIsFlip,
}

// Derive the usual traits - Purpose: Read the action by its word
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize)]
// Spell the variants in snake case - Purpose: Match the documented words
#[serde(rename_all = "snake_case")]
// Define the enumeration called SmallSliceAction - Purpose: Say what a thin slice does to the verdict
pub enum SmallSliceAction {
    // Mark as the default - Purpose: Thin slices never pass silently
    #[default]
    // Variant that fails the gate - Purpose: The safe choice
    Fail,
    // Variant that only warns - Purpose: Chosen on purpose by the user
    Warn,
}

// Derive reading, copying and printing - Purpose: Decode straight from JSON
#[derive(Clone, Debug, serde::Deserialize)]
// Refuse unknown keys and fill missing ones - Purpose: A misspelled limit must not vanish
#[serde(deny_unknown_fields, default)]
// Define the structure called Budget - Purpose: Every declared limit and rule
pub struct Budget {
    // Field holding the overall flip limit - Purpose: Changed answers
    pub maximum_flip_rate: Option<f64>,
    // Field holding the slice flip limit - Purpose: Changed answers per slice
    pub maximum_slice_flip_rate: Option<f64>,
    // Field holding the overall negative flip limit - Purpose: New errors
    pub maximum_negative_flip_rate: Option<f64>,
    // Field holding the slice negative flip limit - Purpose: New errors per slice
    pub maximum_slice_negative_flip_rate: Option<f64>,
    // Field holding the score difference limit - Purpose: Numeric movement
    pub maximum_absolute_difference: Option<f64>,
    // Field holding the slice columns - Purpose: Define the slices
    pub slice_columns: Vec<String>,
    // Field holding the smallest judgeable count - Purpose: Flag thin slices
    pub minimum_slice_count: u64,
    // Field holding the thin slice action - Purpose: Fail or warn
    pub small_slice_action: SmallSliceAction,
    // Field holding the confidence of the upper bound - Purpose: Optional exact interval
    pub confidence_level: Option<f64>,
    // Field holding the tie rule - Purpose: Settle equal scores
    pub tie_rule: TieRule,
    // Field holding the single score cut - Purpose: Positive at or above it
    pub decision_threshold: f64,
    // Field holding the positive answer name - Purpose: Match the labels
    pub positive_label: String,
    // Field holding the negative answer name - Purpose: Match the labels
    pub negative_label: String,
    // Field holding the seal declaration - Purpose: Warn when the sample may have leaked
    pub sample_is_sealed: bool,
}

// Implement the defaults - Purpose: One place holds every default
impl Default for Budget {
    // Define the function called default - Purpose: The values used when a key is absent
    fn default() -> Self {
        // Return the defaults - Purpose: No limits until declared
        Budget { maximum_flip_rate: None, maximum_slice_flip_rate: None, maximum_negative_flip_rate: None, maximum_slice_negative_flip_rate: None, maximum_absolute_difference: None, slice_columns: Vec::new(), minimum_slice_count: 30, small_slice_action: SmallSliceAction::Fail, confidence_level: None, tie_rule: TieRule::FirstColumn, decision_threshold: 0.5, positive_label: "1".to_string(), negative_label: "0".to_string(), sample_is_sealed: false }
    }
}

// Define a function called budget_parse with the bytes of a file - Purpose: Turn it into checked limits
pub fn budget_parse(bytes: &[u8]) -> Outcome<Budget> {
    // Conditional block: refuse a huge budget - Purpose: Bound the work
    if bytes.len() as u64 > BUDGET_MAXIMUM_BYTES { return Err(error_model_configuration("the budget is larger than one mebibyte")); }
    // Refuse repeated keys and broken JSON - Purpose: Never guess which value was meant
    strict_json_checking_check_bytes(bytes).map_err(|reason| error_model_configuration(format!("the budget is not usable JSON: {reason}")))?;
    // Conditional block: the document must be an object - Purpose: A list would be read by position
    if bytes.iter().find(|byte| !byte.is_ascii_whitespace()) != Some(&b'{') { return Err(error_model_configuration("the budget must be a JSON object")); }
    // Decode the budget - Purpose: Unknown keys and wrong types are refused
    let budget: Budget = serde_json::from_slice(bytes).map_err(|error| error_model_configuration(format!("the budget does not match its schema: {error}")))?;
    // Gather the rate limits - Purpose: They share one range
    let rates = [budget.maximum_flip_rate, budget.maximum_slice_flip_rate, budget.maximum_negative_flip_rate, budget.maximum_slice_negative_flip_rate];
    // Conditional block: each rate lies from zero to one - Purpose: Refuse impossible limits
    if rates.iter().flatten().any(|rate| !(0.0..=1.0).contains(rate)) { return Err(error_model_configuration("every rate limit must lie from 0 to 1")); }
    // Conditional block: the difference limit is not negative - Purpose: Differences are never negative
    if budget.maximum_absolute_difference.is_some_and(|limit| limit < 0.0) { return Err(error_model_configuration("maximum_absolute_difference must not be negative")); }
    // Conditional block: at least one limit exists - Purpose: An empty budget would pass everything
    if rates.iter().all(Option::is_none) && budget.maximum_absolute_difference.is_none() { return Err(error_model_configuration("the budget declares no limit")); }
    // Conditional block: a slice limit needs slice columns - Purpose: Otherwise it is never applied
    if (budget.maximum_slice_flip_rate.is_some() || budget.maximum_slice_negative_flip_rate.is_some()) && budget.slice_columns.is_empty() { return Err(error_model_configuration("a slice limit needs slice_columns")); }
    // Conditional block: the slice columns are distinct - Purpose: A repeat would report a slice twice
    if budget.slice_columns.iter().collect::<std::collections::BTreeSet<_>>().len() != budget.slice_columns.len() { return Err(error_model_configuration("slice_columns repeats a name")); }
    // Conditional block: the count is at least one - Purpose: Zero would judge nothing
    if budget.minimum_slice_count == 0 { return Err(error_model_configuration("minimum_slice_count must be at least 1")); }
    // Conditional block: the confidence is strictly between zero and one - Purpose: The ends have no meaning
    if budget.confidence_level.is_some_and(|level| !(level > 0.0 && level < 1.0)) { return Err(error_model_configuration("confidence_level must lie above 0 and below 1")); }
    // Conditional block: the two answer names differ - Purpose: Otherwise no flip could be seen
    if budget.positive_label == budget.negative_label { return Err(error_model_configuration("positive_label and negative_label must differ")); }
    // Return the budget - Purpose: Checked limits
    Ok(budget)
}
