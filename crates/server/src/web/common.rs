//! Types and helpers every feature of the web API shares.
//!
//! Owns: `ErrorBody`, `Done`, `double_option`.
use serde::{Deserialize, Deserializer, Serialize};
use utoipa::ToSchema;

/// The body of every refused request.
#[derive(Serialize, ToSchema)]
pub struct ErrorBody {
    pub error: String,
}

/// The answer of a request with nothing else to say.
#[derive(Serialize, ToSchema)]
pub struct Done {
    pub done: bool,
}

/// For a field of a partial update that can also be cleared: absent leaves it alone (`None`),
/// `null` clears it (`Some(None)`). Use with `#[serde(default, deserialize_with = ...)]`.
pub fn double_option<'de, T, D>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct Patch {
        #[serde(default, deserialize_with = "double_option")]
        due: Option<Option<i64>>,
    }

    #[test]
    fn absent_null_and_a_value_are_three_things() {
        let read = |json: &str| serde_json::from_str::<Patch>(json).unwrap().due;
        assert_eq!(read("{}"), None);
        assert_eq!(read(r#"{"due":null}"#), Some(None));
        assert_eq!(read(r#"{"due":3}"#), Some(Some(3)));
    }
}
