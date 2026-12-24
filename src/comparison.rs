// Import the budget types - Purpose: Limits and rules
use crate::budget::{Budget, SmallSliceAction, TieRule};
// Import the error helpers - Purpose: Refuse inputs that cannot be compared
use crate::error_model::{error_model_configuration, Outcome};
// Import the table types - Purpose: Both sides of the comparison
use crate::prediction_table::{OutputForm, PredictionTable, Row};
// Import the statistics - Purpose: The optional upper bound
use crate::statistics::statistics_upper_bound;
// Import the ordered collections - Purpose: Fixed output order
use std::collections::{BTreeMap, BTreeSet};

// Name the most identifiers listed in one message - Purpose: Keep messages short
const COMPARISON_LISTED_IDENTIFIERS: usize = 10;
// Name the rounding allowance of a difference - Purpose: Binary arithmetic turns eight tenths minus seven tenths into slightly more than one tenth
const COMPARISON_ROUNDING_ALLOWANCE: f64 = 1e-12;
// Name the most distinct values of one slice column - Purpose: Bound the report
const COMPARISON_MAXIMUM_SLICE_VALUES: usize = 10_000;

// Derive cloning, printing and writing - Purpose: Part of the report
#[derive(Clone, Debug, serde::Serialize)]
// Define the structure called Group - Purpose: The figures of the whole set or of one slice
pub struct Group {
    // Field naming the slice column - Purpose: Absent for the whole set
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the column - Purpose: Which column
    pub slice_column: Option<String>,
    // Skip when absent - Purpose: Keep the whole set entry clean
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the value - Purpose: Which slice
    pub slice_value: Option<String>,
    // Field holding the count - Purpose: Examples in the group
    pub count: u64,
    // Field holding the flips - Purpose: Changed answers
    pub flipped: u64,
    // Field holding the flip rate - Purpose: Share changed
    pub flip_rate: f64,
    // Skip when absent - Purpose: Only with a confidence level
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the bound - Purpose: How high the true rate may be
    pub flip_rate_upper_bound: Option<f64>,
    // Skip when absent - Purpose: Only with labels
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the negative flips - Purpose: Right became wrong
    pub negative_flips: Option<u64>,
    // Skip when absent - Purpose: Only with labels
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the negative flip rate - Purpose: Share newly wrong
    pub negative_flip_rate: Option<f64>,
    // Skip when absent - Purpose: Only with labels
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the positive flips - Purpose: Wrong became right
    pub positive_flips: Option<u64>,
    // Skip when absent - Purpose: Only with scores
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the largest difference - Purpose: Numeric movement
    pub maximum_absolute_difference: Option<f64>,
    // Skip when absent - Purpose: Only with scores
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the mean difference - Purpose: Typical movement
    pub mean_absolute_difference: Option<f64>,
    // Field saying the group is thin - Purpose: Too small to judge
    pub too_small: bool,
}

// Derive cloning, printing and writing - Purpose: Part of the report
#[derive(Clone, Debug, serde::Serialize)]
// Define the structure called Finding - Purpose: One reason the gate fails
pub struct Finding {
    // Field holding the kind - Purpose: limit_exceeded, slice_too_small or non_finite_output
    pub kind: &'static str,
    // Skip when absent - Purpose: Only slice findings name a column
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the column - Purpose: Which column
    pub slice_column: Option<String>,
    // Skip when absent - Purpose: Only slice findings name a value
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the value of the slice - Purpose: Which slice
    pub slice_value: Option<String>,
    // Skip when absent - Purpose: Not every kind has a measure
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the measure name - Purpose: Which figure
    pub measure: Option<&'static str>,
    // Skip when absent - Purpose: Not every kind has a figure
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the figure - Purpose: What was observed
    pub value: Option<f64>,
    // Skip when absent - Purpose: Not every kind has a limit
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the limit - Purpose: What was allowed
    pub limit: Option<f64>,
    // Skip when empty - Purpose: Only some kinds list examples
    #[serde(skip_serializing_if = "Vec::is_empty")]
    // Field holding identifiers - Purpose: Where to look
    pub identifiers: Vec<String>,
}

// Derive cloning, printing and writing - Purpose: Part of the report
#[derive(Clone, Debug, serde::Serialize)]
// Define the structure called Warning - Purpose: Something to know that does not fail the gate
pub struct Warning {
    // Field holding the kind - Purpose: A fixed word
    pub kind: &'static str,
    // Field holding the message - Purpose: Plain words
    pub message: String,
}

// Derive cloning, printing and writing - Purpose: The whole answer
#[derive(Clone, Debug, serde::Serialize)]
// Define the structure called Report - Purpose: Everything the comparison found
pub struct Report {
    // Field holding the tool name - Purpose: Say who wrote the report
    pub tool: &'static str,
    // Field holding the version - Purpose: Say which rules applied
    pub version: &'static str,
    // Field holding the verdict - Purpose: within_budget, over_budget or report_only
    pub verdict: &'static str,
    // Field holding the whole set figures - Purpose: The overall view
    pub overall: Group,
    // Field holding the slice figures - Purpose: Sorted by column then value
    pub slices: Vec<Group>,
    // Field holding the findings - Purpose: Empty means pass
    pub findings: Vec<Finding>,
    // Field holding the warnings - Purpose: Said aloud
    pub warnings: Vec<Warning>,
}

// Derive the zero value - Purpose: Every counter starts empty
#[derive(Clone, Default)]
// Define the structure called Tally - Purpose: Running counts of one group
struct Tally {
    // Field holding the count - Purpose: Examples
    count: u64,
    // Field holding the flips - Purpose: Changed answers
    flipped: u64,
    // Field holding the negative flips - Purpose: Newly wrong
    negative: u64,
    // Field holding the positive flips - Purpose: Newly right
    positive: u64,
    // Field holding the largest difference - Purpose: Running maximum
    largest: f64,
    // Field holding the difference sum - Purpose: For the mean
    total: f64,
    // Field holding the difference count - Purpose: Only finite pairs count
    pairs: u64,
}

// Define a function called comparison_decide with a row, class names and the budget - Purpose: Name the answer a model gave, or none
fn comparison_decide(form: OutputForm, row: &Row, classes: &[String], budget: &Budget) -> Option<String> {
    // Conditional block: the label form already holds the answer - Purpose: Nothing to compute
    if form == OutputForm::Label { return Some(row.label.clone()); }
    // Conditional block: a broken number gives no answer - Purpose: Never compare with not-a-number
    if row.scores.iter().any(|score| !score.is_finite()) { return None; }
    // Conditional block: cut a single score at the threshold - Purpose: The two-way rule
    if form == OutputForm::SingleScore { return Some(if row.scores[0] >= budget.decision_threshold { budget.positive_label.clone() } else { budget.negative_label.clone() }); }
    // Find the top score - Purpose: The many-way rule
    let top = row.scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // Find the classes holding it - Purpose: Detect ties
    let winners: Vec<usize> = (0..classes.len()).filter(|&at| row.scores[at] == top).collect();
    // Choose by the tie rule - Purpose: The declared behavior
    let chosen = match (winners.len(), budget.tie_rule) { (1, _) | (_, TieRule::FirstColumn) => winners.first(), (_, TieRule::LastColumn) => winners.last(), (_, TieRule::TieIsFlip) => None };
    // Return the class name - Purpose: The answer
    chosen.map(|&at| classes[at].clone())
}

// Define a function called comparison_require_same_identifiers with two key sets and two names - Purpose: Refuse to compare different examples
fn comparison_require_same_identifiers<A, B>(left: &BTreeMap<String, A>, right: &BTreeMap<String, B>, left_name: &str, right_name: &str) -> Outcome<()> {
    // Collect the identifiers found on one side only - Purpose: Name a few of them
    let differing: Vec<&str> = left.keys().filter(|key| !right.contains_key(*key)).chain(right.keys().filter(|key| !left.contains_key(*key))).take(COMPARISON_LISTED_IDENTIFIERS).map(String::as_str).collect();
    // Conditional block: any difference is refused - Purpose: A partial join hides examples
    if !differing.is_empty() { return Err(error_model_configuration(format!("the {left_name} and {right_name} files hold different examples, for example id {}", differing.join(", ")))); }
    // Report success - Purpose: The sets match
    Ok(())
}

// Define a function called comparison_align_classes with both tables - Purpose: Put converted scores in the original class order
fn comparison_align_classes(original: &PredictionTable, converted: &PredictionTable) -> Outcome<Vec<usize>> {
    // Conditional block: the forms must match - Purpose: A label cannot be compared with a score
    if original.form != converted.form { return Err(error_model_configuration("the original and converted files use different output forms")); }
    // Conditional block: the class names must match - Purpose: Never compare different classes
    if original.classes.iter().collect::<BTreeSet<_>>() != converted.classes.iter().collect::<BTreeSet<_>>() { return Err(error_model_configuration("the original and converted files name different classes")); }
    // Return each original class position in the converted file - Purpose: Match by name
    Ok(original.classes.iter().filter_map(|class| converted.classes.iter().position(|other| other == class)).collect())
}

// Define a function called comparison_group with a tally and the budget - Purpose: Turn counts into the figures of one group
fn comparison_group(slice: Option<(&str, &str)>, tally: &Tally, labelled: bool, numeric: bool, budget: &Budget) -> Group {
    // Take the count as a decimal - Purpose: Rates divide by it
    let count = tally.count as f64;
    // Return the figures - Purpose: Absent figures were not measurable
    Group { slice_column: slice.map(|pair| pair.0.to_string()), slice_value: slice.map(|pair| pair.1.to_string()), count: tally.count, flipped: tally.flipped, flip_rate: tally.flipped as f64 / count, flip_rate_upper_bound: budget.confidence_level.map(|level| statistics_upper_bound(tally.flipped, tally.count, level)), negative_flips: labelled.then_some(tally.negative), negative_flip_rate: labelled.then(|| tally.negative as f64 / count), positive_flips: labelled.then_some(tally.positive), maximum_absolute_difference: (numeric && tally.pairs > 0).then_some(tally.largest), mean_absolute_difference: (numeric && tally.pairs > 0).then(|| tally.total / tally.pairs as f64), too_small: tally.count < budget.minimum_slice_count }
}

// Define a function called comparison_judge with a group, its two limits, and the lists - Purpose: Add the findings and warnings of one group
fn comparison_judge(group: &Group, flip_limit: Option<f64>, negative_limit: Option<f64>, budget: &Budget, findings: &mut Vec<Finding>, warnings: &mut Vec<Warning>) {
    // Build an empty finding for this group - Purpose: Shared slice names
    let blank = |kind| Finding { kind, slice_column: group.slice_column.clone(), slice_value: group.slice_value.clone(), measure: None, value: None, limit: None, identifiers: Vec::new() };
    // Loop block: check each rate against its limit - Purpose: Strictly greater exceeds
    for (measure, value, limit) in [("flip_rate", Some(group.flip_rate), flip_limit), ("negative_flip_rate", group.negative_flip_rate, negative_limit)] {
        // Conditional block: record an exceeded limit - Purpose: Fail the gate
        if let (Some(value), Some(limit)) = (value, limit) && value > limit { findings.push(Finding { measure: Some(measure), value: Some(value), limit: Some(limit), ..blank("limit_exceeded") }); }
    }
    // Conditional block: a thin group under a rate limit is never silent - Purpose: A small sample can hide harm
    if group.too_small && (flip_limit.is_some() || negative_limit.is_some()) {
        // Conditional block: fail or warn as declared - Purpose: The budget chooses
        match budget.small_slice_action {
            // Arm for failing - Purpose: Record a finding
            SmallSliceAction::Fail => findings.push(Finding { measure: Some("count"), value: Some(group.count as f64), limit: Some(budget.minimum_slice_count as f64), ..blank("slice_too_small") }),
            // Arm for warning - Purpose: Say it aloud
            SmallSliceAction::Warn => warnings.push(Warning { kind: "slice_too_small", message: format!("{} holds {} examples, fewer than {}", group.slice_value.as_ref().map_or("the whole set".to_string(), |value| format!("the slice {}={value}", group.slice_column.as_deref().unwrap_or(""))), group.count, budget.minimum_slice_count) }),
        }
    }
}

// Define a function called comparison_run with both tables, optional labels and the budget - Purpose: Produce every figure and finding
pub fn comparison_run(original: &PredictionTable, converted: &PredictionTable, labels: Option<&BTreeMap<String, String>>, budget: &Budget) -> Outcome<Report> {
    // Match the forms and class order - Purpose: Refuse files that do not correspond
    let order = comparison_align_classes(original, converted)?;
    // Require equal example sets - Purpose: Never join partially
    comparison_require_same_identifiers(&original.rows, &converted.rows, "original", "converted")?;
    // Note whether scores exist - Purpose: Differences need numbers
    let numeric = original.form != OutputForm::Label;
    // Conditional block: a difference limit needs scores - Purpose: Otherwise it is never applied
    if !numeric && budget.maximum_absolute_difference.is_some() { return Err(error_model_configuration("maximum_absolute_difference needs score columns")); }
    // Conditional block: negative flip limits need labels - Purpose: Otherwise they are never applied
    if labels.is_none() && (budget.maximum_negative_flip_rate.is_some() || budget.maximum_slice_negative_flip_rate.is_some()) { return Err(error_model_configuration("a negative flip limit needs a labels file")); }
    // Conditional block: check the labels against the examples - Purpose: Equal sets and known class names
    if let Some(truth) = labels {
        // Require equal example sets - Purpose: Every example is judged
        comparison_require_same_identifiers(&original.rows, truth, "predictions", "labels")?;
        // List the answers a score model can give - Purpose: Catch labels spelled differently
        let known: Vec<&String> = match original.form { OutputForm::Label => Vec::new(), OutputForm::SingleScore => vec![&budget.positive_label, &budget.negative_label], OutputForm::ClassScores => original.classes.iter().collect() };
        // Conditional block: every label is a possible answer - Purpose: Otherwise every answer looks wrong
        if numeric && let Some((key, _)) = truth.iter().find(|(_, label)| !known.contains(label)) { return Err(error_model_configuration(format!("the label of id {key} is not one of the class names"))); }
    }
    // Conditional block: each slice column is named once - Purpose: A repeat would count every example twice
    if budget.slice_columns.iter().collect::<BTreeSet<_>>().len() != budget.slice_columns.len() { return Err(error_model_configuration("a slice column is named twice")); }
    // Find the slice columns - Purpose: They come from the original file
    let columns: Vec<(usize, Option<usize>, &String)> = budget.slice_columns.iter().map(|name| original.attribute_names.iter().position(|other| other == name).map(|at| (at, converted.attribute_names.iter().position(|other| other == name), name)).ok_or_else(|| error_model_configuration(format!("the original file has no slice column named {name}")))).collect::<Outcome<_>>()?;
    // Create the tallies - Purpose: One for the whole set and one per slice
    let (mut overall, mut slices): (Tally, BTreeMap<(&str, &str), Tally>) = (Tally::default(), BTreeMap::new());
    // Create the value counters - Purpose: Bound the slice count per column
    let mut distinct = vec![0_usize; columns.len()];
    // Create the list of broken examples - Purpose: Non-finite scores
    let mut broken: Vec<String> = Vec::new();
    // Create the broken counter - Purpose: The list is capped and the count is not
    let mut broken_count = 0_u64;
    // Loop block: judge every example in identifier order - Purpose: A fixed order gives fixed output
    for (key, left) in &original.rows {
        // Take the converted row - Purpose: The sets were already matched
        let Some(found) = converted.rows.get(key) else { continue };
        // Put its scores in the original order - Purpose: Match classes by name
        let right = Row { label: found.label.clone(), scores: if order.is_empty() { found.scores.clone() } else { order.iter().map(|&at| found.scores[at]).collect() }, attributes: Vec::new() };
        // Decide both answers - Purpose: Apply the same rule to both
        let (before, after) = (comparison_decide(original.form, left, &original.classes, budget), comparison_decide(original.form, &right, &original.classes, budget));
        // Conditional block: note broken numbers - Purpose: They are findings of their own
        if left.scores.iter().chain(&right.scores).any(|score| !score.is_finite()) {
            // Count the example - Purpose: Report how many
            broken_count += 1;
            // Keep a few identifiers - Purpose: Say where to look
            if broken.len() < COMPARISON_LISTED_IDENTIFIERS { broken.push(key.clone()); }
        }
        // Decide whether the answer changed - Purpose: A missing answer counts as changed
        let flipped = before.is_none() || before != after;
        // Judge both against the label - Purpose: Direction of the change
        let (was_right, is_right) = labels.and_then(|truth| truth.get(key)).map_or((false, false), |label| (before.as_ref() == Some(label), after.as_ref() == Some(label)));
        // Measure the finite score differences - Purpose: Numeric movement
        let differences: Vec<f64> = left.scores.iter().zip(&right.scores).filter(|(a, b)| a.is_finite() && b.is_finite()).map(|(a, b)| (a - b).abs().min(f64::MAX)).collect();
        // Define how one example adds to one tally - Purpose: Used for the whole set and each slice
        let add = |tally: &mut Tally| {
            // Count the example - Purpose: Group size
            tally.count += 1;
            // Count a flip - Purpose: Changed answer
            tally.flipped += u64::from(flipped);
            // Count a negative flip - Purpose: Newly wrong
            tally.negative += u64::from(was_right && !is_right);
            // Count a positive flip - Purpose: Newly right
            tally.positive += u64::from(!was_right && is_right);
            // Loop block: add each difference - Purpose: Maximum, sum and count
            for &difference in &differences { tally.largest = tally.largest.max(difference); tally.total = (tally.total + difference).min(f64::MAX); tally.pairs += 1; }
        };
        // Add to the whole set - Purpose: The overall figures
        add(&mut overall);
        // Loop block: add to the slice of each slice column - Purpose: One pass serves all groups
        for (column, (at, other, name)) in columns.iter().enumerate() {
            // Take the slice value - Purpose: It names the slice
            let value = left.attributes[*at].as_str();
            // Conditional block: a repeated slice column must agree - Purpose: Otherwise the files describe different examples
            if other.is_some_and(|other| found.attributes[other] != value) { return Err(error_model_configuration(format!("the slice column {name} differs between the files for id {key}"))); }
            // Find or make the slice tally - Purpose: Count its examples
            let tally = slices.entry((name.as_str(), value)).or_default();
            // Conditional block: bound the distinct values - Purpose: An identifier-like column is a mistake
            if tally.count == 0 { distinct[column] += 1; if distinct[column] > COMPARISON_MAXIMUM_SLICE_VALUES { return Err(error_model_configuration(format!("the slice column {name} has more than 10000 distinct values"))); } }
            // Add to the slice - Purpose: The slice figures
            add(tally);
        }
    }
    // Build the whole set figures - Purpose: The overall view
    let overall = comparison_group(None, &overall, labels.is_some(), numeric, budget);
    // Build the slice figures - Purpose: Already sorted by column then value
    let slices: Vec<Group> = slices.iter().map(|(slice, tally)| comparison_group(Some(*slice), tally, labels.is_some(), numeric, budget)).collect();
    // Create the lists - Purpose: Findings and warnings
    let (mut findings, mut warnings) = (Vec::new(), Vec::new());
    // Conditional block: broken numbers fail the gate - Purpose: A converted model must give numbers
    if broken_count > 0 { findings.push(Finding { kind: "non_finite_output", slice_column: None, slice_value: None, measure: Some("count"), value: Some(broken_count as f64), limit: None, identifiers: broken }); }
    // Conditional block: check the largest difference - Purpose: Strictly greater exceeds
    if let (Some(value), Some(limit)) = (overall.maximum_absolute_difference, budget.maximum_absolute_difference) && value > limit + COMPARISON_ROUNDING_ALLOWANCE { findings.push(Finding { kind: "limit_exceeded", slice_column: None, slice_value: None, measure: Some("maximum_absolute_difference"), value: Some(value), limit: Some(limit), identifiers: Vec::new() }); }
    // Judge the whole set - Purpose: Overall limits
    comparison_judge(&overall, budget.maximum_flip_rate, budget.maximum_negative_flip_rate, budget, &mut findings, &mut warnings);
    // Loop block: judge every slice - Purpose: Slice limits
    for group in &slices { comparison_judge(group, budget.maximum_slice_flip_rate, budget.maximum_slice_negative_flip_rate, budget, &mut findings, &mut warnings); }
    // Conditional block: mention an undeclared seal - Purpose: A leaked sample flatters the model
    if !budget.sample_is_sealed { warnings.push(Warning { kind: "sample_not_sealed", message: "the budget does not declare the test sample sealed".to_string() }); }
    // Conditional block: say what labels would add - Purpose: Never imply errors were checked
    if labels.is_none() { warnings.push(Warning { kind: "labels_missing", message: "no labels file was given, so negative flips were not measured".to_string() }); }
    // Conditional block: say that no numbers exist - Purpose: Never imply differences were checked
    if !numeric { warnings.push(Warning { kind: "no_numeric_outputs", message: "the files hold labels only, so numeric differences were not measured".to_string() }); }
    // Return the report - Purpose: The gate passes only with no finding
    Ok(Report { tool: "conversion_equivalence_gate", version: env!("CARGO_PKG_VERSION"), verdict: if findings.is_empty() { "within_budget" } else { "over_budget" }, overall, slices, findings, warnings })
}
