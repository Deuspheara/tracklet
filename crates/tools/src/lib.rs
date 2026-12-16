//! What an agent can do, said once: each tool's name, inputs, effect and undo, and the gate
//! that decides whether a call may happen now, needs a person, or may not happen at all
//!. MCP and our agent are two views of the
//! same registry.
//!
//! Owns: `ToolSpec`, `Tool`, `Registry`, `ActingContext`, `Preview`, `input_hash`.
//! Parts: `gate` (permission and limits).
//! Not allowed: IO, storage, or the product's rules: tools are implemented by the server.
mod gate;

pub use gate::{BatchGrant, Decision, Gate, Limits, Policy, Refusal, Written};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use uuid::Uuid;

/// Who a call is made for, and with what.
#[derive(Clone, Debug)]
pub struct ActingContext {
    pub workspace: Uuid,
    /// Whose rights bound the call.
    pub on_behalf_of: Uuid,
    /// What the person allowed this caller: a run's grant, or a key's scopes.
    pub grant: Grant,
    /// The agent run the call belongs to, if any.
    pub run: Option<Uuid>,
    /// Names this call: running it again must not act again.
    pub call: Uuid,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    pub read: bool,
    pub write: bool,
}

/// What a call does, from the least to the most consequential.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    Read,
    /// Writes rows of ours that can be undone.
    Write,
    /// Removes or closes things.
    Destructive,
    /// Leaves Tracklet: a message or comment elsewhere.
    External,
}

/// How a call can be taken back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UndoKind {
    /// The rows are put back as they were.
    Inverse,
    /// Something new is done elsewhere to make up for it.
    Compensate,
    None,
}

#[derive(Clone, Debug)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    /// A JSON Schema of the input.
    pub input: Value,
    /// The schema is closed and complete, so the model API can hold replies to it.
    pub strict: bool,
    pub undo: UndoKind,
}

/// A thing a call depends on, and the state it was in when the call was shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    /// What it is, such as `issue` or `pull_request`.
    pub kind: String,
    pub id: String,
    /// `None`: it did not exist.
    pub version: Option<String>,
}

/// What a call would do: shown for approval, counted, and checked again before writing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preview {
    /// In words a person can approve.
    pub summary: String,
    pub effect: Effect,
    /// Rows it would write.
    pub rows: u32,
    pub targets: Vec<Target>,
}

/// What a call did.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    /// For whoever called.
    pub result: Value,
    /// What undoing needs; `None`: nothing to undo.
    pub undo: Option<Value>,
}

#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    /// The input is wrong, or names something that cannot be acted on.
    #[error("{0}")]
    Invalid(String),
    /// The person on whose behalf it runs may not do this.
    #[error("{0}")]
    Forbidden(String),
    /// A target is no longer as it was shown.
    #[error("it changed since it was shown: {0}")]
    TargetChanged(String),
    /// Worth another try.
    #[error("{0}")]
    Unavailable(String),
}

#[async_trait]
pub trait Tool: Send + Sync {
    fn spec(&self) -> &ToolSpec;
    /// Whether it never changes anything a session is accountable for.
    fn reads(&self) -> bool {
        false
    }
    /// What the call would do. Changes nothing; checks the person's rights.
    async fn preview(&self, ctx: &ActingContext, input: &Value) -> Result<Preview, ToolError>;
    /// Do it. Fails with `TargetChanged` if a target is no longer as in `expected`. Running it
    /// again with the same `ctx.call` acts once.
    async fn run(
        &self,
        ctx: &ActingContext,
        input: &Value,
        expected: &[Target],
    ) -> Result<Outcome, ToolError>;
    /// Take back what `run` reported in `undo`; refused if things changed since.
    async fn undo(&self, ctx: &ActingContext, undo: &Value) -> Result<(), ToolError>;
}

/// The tools, in the order they are always listed (a stable order keeps a model's cache warm).
#[derive(Clone, Default)]
pub struct Registry {
    tools: Vec<Arc<dyn Tool>>,
}

impl Registry {
    /// Panics on two tools of one name: a programming error.
    pub fn with(mut self, tool: Arc<dyn Tool>) -> Self {
        let name = tool.spec().name;
        assert!(self.get(name).is_none(), "two tools named {name}");
        self.tools.push(tool);
        self.tools.sort_by_key(|t| t.spec().name);
        self
    }

    pub fn get(&self, name: &str) -> Option<&Arc<dyn Tool>> {
        self.tools.iter().find(|t| t.spec().name == name)
    }

    pub fn specs(&self) -> impl Iterator<Item = &ToolSpec> {
        self.tools.iter().map(|t| t.spec())
    }
}

/// `value` written the same way however its keys were ordered.
fn canonical(value: &Value, out: &mut String) {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for key in keys {
                out.push_str(&Value::String(key.clone()).to_string());
                out.push(':');
                canonical(&map[key], out);
                out.push(',');
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for item in items {
                canonical(item, out);
                out.push(',');
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// What an approval is bound to: this tool with exactly this input.
pub fn input_hash(tool: &str, input: &Value) -> String {
    let mut text = format!("{tool}\n");
    canonical(input, &mut text);
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_approval_is_bound_to_the_tool_and_every_value() {
        let a = input_hash("link", &json!({"issue": "ENG-1", "pr": "a/b#1"}));
        let reordered: Value = serde_json::from_str(r#"{"pr":"a/b#1","issue":"ENG-1"}"#).unwrap();
        assert_eq!(a, input_hash("link", &reordered));
        assert_ne!(a, input_hash("unlink", &reordered));
        assert_ne!(
            a,
            input_hash("link", &json!({"issue": "ENG-2", "pr": "a/b#1"}))
        );
        assert_ne!(
            a,
            input_hash(
                "link",
                &json!({"issue": "ENG-1", "pr": "a/b#1", "comment": ""})
            )
        );
        // Text cannot pose as structure.
        assert_ne!(
            input_hash("t", &json!({"a": "1,\"b\":2"})),
            input_hash("t", &json!({"a": "1", "b": 2}))
        );
    }
}
