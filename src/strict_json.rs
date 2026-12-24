// Import the visitor traits - Purpose: Watch every object while parsing
use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};
// Import the JSON value - Purpose: The parsed document
use serde_json::{Map, Number, Value};

// Define the structure called StrictSeed - Purpose: Parse any value while refusing repeated keys
struct StrictSeed;

// Implement the seed - Purpose: Hand every value to the strict visitor
impl<'de> DeserializeSeed<'de> for StrictSeed {
    // Name the produced type - Purpose: A plain JSON value
    type Value = Value;
    // Define deserialize - Purpose: Accept any JSON type
    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        // Visit whatever comes - Purpose: The parser enforces its depth limit
        deserializer.deserialize_any(self)
    }
}

// Implement the visitor - Purpose: Rebuild the value one piece at a time
impl<'de> Visitor<'de> for StrictSeed {
    // Name the produced type - Purpose: A plain JSON value
    type Value = Value;
    // Define the expectation text - Purpose: Used in parser messages
    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        // Write the words - Purpose: Any JSON is welcome
        formatter.write_str("a JSON value")
    }
    // Define booleans - Purpose: Keep them
    fn visit_bool<E: Error>(self, value: bool) -> Result<Value, E> {
        // Wrap - Purpose: Boolean value
        Ok(Value::Bool(value))
    }
    // Define signed integers - Purpose: Keep them exact
    fn visit_i64<E: Error>(self, value: i64) -> Result<Value, E> {
        // Wrap - Purpose: Number value
        Ok(Value::Number(value.into()))
    }
    // Define unsigned integers - Purpose: Keep them exact
    fn visit_u64<E: Error>(self, value: u64) -> Result<Value, E> {
        // Wrap - Purpose: Number value
        Ok(Value::Number(value.into()))
    }
    // Define decimals - Purpose: Keep finite ones
    fn visit_f64<E: Error>(self, value: f64) -> Result<Value, E> {
        // Wrap or refuse - Purpose: JSON has no infinity
        Number::from_f64(value).map(Value::Number).ok_or_else(|| E::custom("number is not finite"))
    }
    // Define strings - Purpose: Keep them
    fn visit_str<E: Error>(self, value: &str) -> Result<Value, E> {
        // Wrap - Purpose: String value
        Ok(Value::String(value.to_string()))
    }
    // Define null - Purpose: Keep it
    fn visit_unit<E: Error>(self) -> Result<Value, E> {
        // Wrap - Purpose: Null value
        Ok(Value::Null)
    }
    // Define lists - Purpose: Parse every item strictly
    fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        // Start empty - Purpose: Collect items
        let mut items = Vec::new();
        // Loop block: take each item - Purpose: Strict all the way down
        while let Some(item) = access.next_element_seed(StrictSeed)? {
            // Keep it - Purpose: Preserve order
            items.push(item);
        }
        // Return the list - Purpose: Done
        Ok(Value::Array(items))
    }
    // Define objects - Purpose: This is where repeats are caught
    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        // Start empty - Purpose: Collect members
        let mut members = Map::new();
        // Loop block: take each member - Purpose: Check the key before keeping it
        while let Some(key) = access.next_key::<String>()? {
            // Parse the value - Purpose: Strict all the way down
            let value = access.next_value_seed(StrictSeed)?;
            // Conditional block: a second use of a key is refused - Purpose: Two readers could disagree
            if members.insert(key.clone(), value).is_some() {
                // Return the error - Purpose: Name the key
                return Err(A::Error::custom(format!("repeated key \"{key}\"")));
            }
        }
        // Return the object - Purpose: Done
        Ok(Value::Object(members))
    }
}

// Define a function called strict_json_parse with bytes - Purpose: Parse a document from outside
pub fn strict_json_parse(bytes: &[u8]) -> Result<Value, String> {
    // Open a parser - Purpose: Read from the bytes
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    // Parse strictly - Purpose: Repeats are errors
    let value = StrictSeed.deserialize(&mut deserializer).map_err(|error| error.to_string())?;
    // Require the end - Purpose: No trailing text
    deserializer.end().map_err(|error| error.to_string())?;
    // Return the value - Purpose: Hand it over
    Ok(value)
}

// Define a function called strict_json_canonical with a value - Purpose: One byte form for hashing and signing
pub fn strict_json_canonical(value: &Value) -> Vec<u8> {
    // Start a buffer - Purpose: Collect the bytes
    let mut buffer = Vec::new();
    // Write the value - Purpose: Sorted keys, no spaces
    strict_json_write(value, &mut buffer);
    // Return the bytes - Purpose: Hand them over
    buffer
}

// Define a function called strict_json_write with a value and a buffer - Purpose: Recursive canonical writer
fn strict_json_write(value: &Value, buffer: &mut Vec<u8>) {
    // Choose by type - Purpose: Only lists and objects need care
    match value {
        // Lists keep their order - Purpose: Order is meaning
        Value::Array(items) => {
            // Open the list - Purpose: JSON syntax
            buffer.push(b'[');
            // Loop block: write items - Purpose: Comma separated
            for (index, item) in items.iter().enumerate() {
                // Separate - Purpose: Not before the first
                if index > 0 { buffer.push(b','); }
                // Write the item - Purpose: Recurse
                strict_json_write(item, buffer);
            }
            // Close the list - Purpose: JSON syntax
            buffer.push(b']');
        }
        // Objects are sorted by key - Purpose: Independent of any library setting
        Value::Object(members) => {
            // Collect the keys - Purpose: To sort them
            let mut keys: Vec<&String> = members.keys().collect();
            // Sort by bytes - Purpose: Same order everywhere
            keys.sort();
            // Open the object - Purpose: JSON syntax
            buffer.push(b'{');
            // Loop block: write members - Purpose: Comma separated
            for (index, key) in keys.into_iter().enumerate() {
                // Separate - Purpose: Not before the first
                if index > 0 { buffer.push(b','); }
                // Write the key - Purpose: Escaped by the library
                buffer.extend(Value::String(key.clone()).to_string().into_bytes());
                // Write the colon - Purpose: JSON syntax
                buffer.push(b':');
                // Write the value - Purpose: Recurse
                strict_json_write(&members[key], buffer);
            }
            // Close the object - Purpose: JSON syntax
            buffer.push(b'}');
        }
        // Everything else has one spelling - Purpose: Use the library
        other => buffer.extend(other.to_string().into_bytes()),
    }
}
