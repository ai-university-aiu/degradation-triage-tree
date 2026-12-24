// Import the parsing traits - Purpose: Build values while watching for repeated keys
use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};
// Import JSON values - Purpose: The parsed result
use serde_json::{Map, Number, Value};

// Define the structure called Strict - Purpose: The seed and visitor that rebuild a value key by key
struct Strict;

// Implement the seed - Purpose: Every nested value is parsed the same strict way
impl<'de> DeserializeSeed<'de> for Strict {
    // Name the result type - Purpose: A JSON value
    type Value = Value;
    // Define parsing - Purpose: Hand the visitor to the parser
    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> { deserializer.deserialize_any(self) }
}

// Implement the visitor - Purpose: One method for each JSON kind
impl<'de> Visitor<'de> for Strict {
    // Name the result type - Purpose: A JSON value
    type Value = Value;
    // Describe what is expected - Purpose: Used in parse messages
    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result { formatter.write_str("a JSON value") }
    // Accept true and false - Purpose: Flags
    fn visit_bool<E: Error>(self, value: bool) -> Result<Value, E> { Ok(Value::Bool(value)) }
    // Accept negative whole numbers - Purpose: Kept exact
    fn visit_i64<E: Error>(self, value: i64) -> Result<Value, E> { Ok(Value::from(value)) }
    // Accept positive whole numbers - Purpose: Kept exact
    fn visit_u64<E: Error>(self, value: u64) -> Result<Value, E> { Ok(Value::from(value)) }
    // Accept decimals - Purpose: Only finite numbers exist in JSON
    fn visit_f64<E: Error>(self, value: f64) -> Result<Value, E> { Number::from_f64(value).map(Value::Number).ok_or_else(|| E::custom("a number that is not finite")) }
    // Accept text - Purpose: Strings
    fn visit_str<E: Error>(self, value: &str) -> Result<Value, E> { Ok(Value::from(value)) }
    // Accept null - Purpose: Refused later by the readers where it is wrong
    fn visit_unit<E: Error>(self) -> Result<Value, E> { Ok(Value::Null) }
    // Accept a list - Purpose: Parse each item strictly
    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Value, A::Error> {
        // Create the list - Purpose: Collect items
        let mut list = Vec::new();
        // Loop block: take each item - Purpose: In order
        while let Some(item) = items.next_element_seed(Strict)? { list.push(item); }
        // Return the list - Purpose: Done
        Ok(Value::Array(list))
    }
    // Accept an object - Purpose: Refuse the second use of a key
    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Value, A::Error> {
        // Create the object - Purpose: Collect entries
        let mut object = Map::new();
        // Loop block: take each key - Purpose: Keys arrive with escapes already decoded
        while let Some(key) = entries.next_key::<String>()? {
            // Conditional block: the key was seen - Purpose: One value would silently replace the other
            if object.contains_key(&key) { return Err(A::Error::custom(format!("repeated key \"{key}\""))); }
            // Parse the value - Purpose: Strictly
            let value = entries.next_value_seed(Strict)?;
            // Keep the entry - Purpose: Store it
            object.insert(key, value);
        }
        // Return the object - Purpose: Done
        Ok(Value::Object(object))
    }
}

// Define a function called strict_json_parse with bytes - Purpose: Parse exactly one JSON document and refuse repeated keys and trailing text; nesting is bounded by the parser's own limit
pub fn strict_json_parse(bytes: &[u8]) -> Result<Value, String> {
    // Create the parser - Purpose: Over the whole input
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    // Parse one value - Purpose: Strictly
    let value = Strict.deserialize(&mut deserializer).map_err(|error| error.to_string())?;
    // Refuse anything after it - Purpose: One document only
    deserializer.end().map_err(|error| error.to_string())?;
    // Return the value - Purpose: Done
    Ok(value)
}
