// Import the serde reading traits - Purpose: Walk a document without keeping it
use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};
// Import the set - Purpose: Remember the keys of one object
use std::collections::HashSet;

// Derive copying - Purpose: The same walker is reused at every depth
#[derive(Clone, Copy)]
// Define the structure called Walker - Purpose: Read every value and keep none
struct Walker;

// Implement seeding - Purpose: Let nested values be walked the same way
impl<'de> DeserializeSeed<'de> for Walker {
    // Name the result - Purpose: Nothing is produced
    type Value = ();
    // Define the function called deserialize - Purpose: Accept any kind of value
    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        // Hand the walker to the reader - Purpose: It reports each kind found
        deserializer.deserialize_any(self)
    }
}

// Implement visiting - Purpose: Check objects and pass over everything else
impl<'de> Visitor<'de> for Walker {
    // Name the result - Purpose: Nothing is produced
    type Value = ();
    // Define the function called expecting - Purpose: Required wording for reader errors
    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        // Write the wording - Purpose: Any value is fine
        formatter.write_str("a JSON value")
    }
    // Accept a truth value - Purpose: It has no keys
    fn visit_bool<E>(self, _value: bool) -> Result<(), E> { Ok(()) }
    // Accept a whole number - Purpose: It has no keys
    fn visit_i64<E>(self, _value: i64) -> Result<(), E> { Ok(()) }
    // Accept a positive whole number - Purpose: It has no keys
    fn visit_u64<E>(self, _value: u64) -> Result<(), E> { Ok(()) }
    // Accept a decimal number - Purpose: It has no keys
    fn visit_f64<E>(self, _value: f64) -> Result<(), E> { Ok(()) }
    // Accept text - Purpose: It has no keys
    fn visit_str<E>(self, _value: &str) -> Result<(), E> { Ok(()) }
    // Accept null - Purpose: It has no keys
    fn visit_unit<E>(self) -> Result<(), E> { Ok(()) }
    // Define the function called visit_seq - Purpose: Objects may hide inside lists
    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<(), A::Error> {
        // Loop block: walk each item - Purpose: Reach nested objects
        while items.next_element_seed(self)?.is_some() {}
        // Report success - Purpose: The list passed
        Ok(())
    }
    // Define the function called visit_map - Purpose: One object may name each key once
    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<(), A::Error> {
        // Create the key set - Purpose: Track this object only
        let mut seen = HashSet::new();
        // Loop block: check each key and walk its value - Purpose: Find repeats at any depth
        while let Some(key) = entries.next_key::<String>()? {
            // Conditional block: refuse a repeated key - Purpose: A silent overwrite could loosen a limit
            if !seen.insert(key.clone()) { return Err(A::Error::custom(format!("the key {key:?} is repeated"))); }
            // Walk the value - Purpose: It may hold objects
            entries.next_value_seed(self)?;
        }
        // Report success - Purpose: The object passed
        Ok(())
    }
}

// Define a function called strict_json_checking_check_bytes with the bytes - Purpose: Refuse repeated keys and malformed JSON
pub fn strict_json_checking_check_bytes(bytes: &[u8]) -> Result<(), String> {
    // Create the reader - Purpose: It tracks line and column
    let mut reader = serde_json::Deserializer::from_slice(bytes);
    // Walk the document and require its end - Purpose: Report the first problem
    Walker.deserialize(&mut reader).and_then(|()| reader.end()).map_err(|error| error.to_string())
}
