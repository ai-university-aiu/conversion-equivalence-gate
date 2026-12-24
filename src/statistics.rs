// Define a function called statistics_lower_tail with events, count and rate - Purpose: Chance of seeing at most that many events when the true rate is the given one
fn statistics_lower_tail(events: u64, count: u64, rate: f64) -> f64 {
    // Take the logarithms of the rate and its complement - Purpose: Work in logarithms so large counts do not underflow
    let (log_rate, log_rest) = (libm::log(rate), libm::log1p(-rate));
    // Take the logarithm of the count factorial - Purpose: Shared by every term
    let log_count = libm::lgamma(count as f64 + 1.0);
    // Sum the terms from zero to the events - Purpose: The binomial distribution
    (0..=events).map(|hit| libm::exp(log_count - libm::lgamma(hit as f64 + 1.0) - libm::lgamma((count - hit) as f64 + 1.0) + hit as f64 * log_rate + (count - hit) as f64 * log_rest)).sum()
}

// Define a function called statistics_upper_bound with events, count and confidence - Purpose: The one-sided Clopper-Pearson upper bound of a rate
pub fn statistics_upper_bound(events: u64, count: u64, confidence: f64) -> f64 {
    // Conditional block: when every example is an event the bound is one - Purpose: Nothing larger exists
    if events >= count { return 1.0; }
    // Start with the whole range - Purpose: The answer lies inside it
    let (mut low, mut high) = (0.0_f64, 1.0_f64);
    // Loop block: halve the range one hundred times - Purpose: Find where the tail equals one minus the confidence
    for _ in 0..100 {
        // Take the middle - Purpose: Next candidate rate
        let middle = 0.5 * (low + high);
        // Keep the half that holds the answer - Purpose: The tail falls as the rate rises
        if statistics_lower_tail(events, count, middle) > 1.0 - confidence { low = middle; } else { high = middle; }
    }
    // Return the middle of what is left - Purpose: The bound
    0.5 * (low + high)
}
