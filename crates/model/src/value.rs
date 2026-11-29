//! Dynamically typed field values. Entities travel on the wire and live in the
//! client pool as `Row { fields: BTreeMap<String, Value> }`; typed structs are
//! thin views generated from the same metadata.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Str(String),
    Id(Uuid),
    Ids(Vec<Uuid>),
    Bytes(#[serde(with = "serde_bytes")] Vec<u8>),
}

pub type Fields = BTreeMap<String, Value>;

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        if let Value::Str(s) = self {
            Some(s)
        } else {
            None
        }
    }
    pub fn as_int(&self) -> Option<i64> {
        if let Value::Int(i) = self {
            Some(*i)
        } else {
            None
        }
    }
    pub fn as_id(&self) -> Option<Uuid> {
        if let Value::Id(i) = self {
            Some(*i)
        } else {
            None
        }
    }
    pub fn as_ids(&self) -> Option<&[Uuid]> {
        if let Value::Ids(i) = self {
            Some(i)
        } else {
            None
        }
    }
    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }
}

/// Static type of a field (used for validation and the schema hash).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldType {
    Id,
    OptId,
    Str,
    OptStr,
    Int,
    OptInt,
    Bool,
    Ids,
    /// Loro rich-text document (stored as a snapshot, synced as update bytes).
    Loro,
}

impl FieldType {
    pub const fn tag(self) -> u8 {
        self as u8
    }
    pub fn accepts(self, v: &Value) -> bool {
        use FieldType::*;
        matches!(
            (self, v),
            (OptId | OptStr | OptInt, Value::Null)
                | (Id | OptId, Value::Id(_))
                | (Str | OptStr, Value::Str(_))
                | (Int | OptInt, Value::Int(_))
                | (Bool, Value::Bool(_))
                | (Ids, Value::Ids(_))
                | (Loro, Value::Bytes(_))
        )
    }
}

/// Conversion between Rust field types and `Value`.
pub trait FieldValue: Sized {
    const TY: FieldType;
    fn to_value(&self) -> Value;
    fn from_value(v: &Value) -> Option<Self>;
}

impl FieldValue for Uuid {
    const TY: FieldType = FieldType::Id;
    fn to_value(&self) -> Value {
        Value::Id(*self)
    }
    fn from_value(v: &Value) -> Option<Self> {
        v.as_id()
    }
}
impl FieldValue for Option<Uuid> {
    const TY: FieldType = FieldType::OptId;
    fn to_value(&self) -> Value {
        self.map_or(Value::Null, Value::Id)
    }
    fn from_value(v: &Value) -> Option<Self> {
        match v {
            Value::Null => Some(None),
            Value::Id(i) => Some(Some(*i)),
            _ => None,
        }
    }
}
impl FieldValue for String {
    const TY: FieldType = FieldType::Str;
    fn to_value(&self) -> Value {
        Value::Str(self.clone())
    }
    fn from_value(v: &Value) -> Option<Self> {
        v.as_str().map(str::to_owned)
    }
}
impl FieldValue for Option<String> {
    const TY: FieldType = FieldType::OptStr;
    fn to_value(&self) -> Value {
        self.clone().map_or(Value::Null, Value::Str)
    }
    fn from_value(v: &Value) -> Option<Self> {
        match v {
            Value::Null => Some(None),
            Value::Str(s) => Some(Some(s.clone())),
            _ => None,
        }
    }
}
impl FieldValue for i64 {
    const TY: FieldType = FieldType::Int;
    fn to_value(&self) -> Value {
        Value::Int(*self)
    }
    fn from_value(v: &Value) -> Option<Self> {
        v.as_int()
    }
}
impl FieldValue for Option<i64> {
    const TY: FieldType = FieldType::OptInt;
    fn to_value(&self) -> Value {
        self.map_or(Value::Null, Value::Int)
    }
    fn from_value(v: &Value) -> Option<Self> {
        match v {
            Value::Null => Some(None),
            Value::Int(i) => Some(Some(*i)),
            _ => None,
        }
    }
}
impl FieldValue for bool {
    const TY: FieldType = FieldType::Bool;
    fn to_value(&self) -> Value {
        Value::Bool(*self)
    }
    fn from_value(v: &Value) -> Option<Self> {
        if let Value::Bool(b) = v {
            Some(*b)
        } else {
            None
        }
    }
}
impl FieldValue for Vec<Uuid> {
    const TY: FieldType = FieldType::Ids;
    fn to_value(&self) -> Value {
        Value::Ids(self.clone())
    }
    fn from_value(v: &Value) -> Option<Self> {
        v.as_ids().map(<[Uuid]>::to_vec)
    }
}
/// Loro document bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoroBytes(pub Vec<u8>);
impl FieldValue for LoroBytes {
    const TY: FieldType = FieldType::Loro;
    fn to_value(&self) -> Value {
        Value::Bytes(self.0.clone())
    }
    fn from_value(v: &Value) -> Option<Self> {
        if let Value::Bytes(b) = v {
            Some(LoroBytes(b.clone()))
        } else {
            None
        }
    }
}
