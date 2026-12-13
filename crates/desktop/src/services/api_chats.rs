//! Chats with the agent (`crates/server/src/ai/chats.rs`): the person's past chats, one chat with
//! the reply being written, and sending a message. Stopping, approving and undoing are in
//! `api_ai`.
//!
//! Owns: `Chats`, `ChatSummary`, `Chat`, `Turn`, `Block`, `Step` and the matching `ApiClient`
//! methods.
//! Not allowed: rendering, or wording what is shown.
use super::api_ai::{
    Approval, Limit, going, id_of, list, parse_approval, parse_limit, problem, text,
};
use crate::api_client::ApiClient;
use crate::i18n;
use reqwest::Method;
use serde_json::{Value, json};
use std::future::Future;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub struct ChatSummary {
    pub id: Uuid,
    /// What was asked first.
    pub title: String,
    /// Of its last run.
    pub status: String,
    pub used_at: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chats {
    /// The one used last first.
    pub chats: Vec<ChatSummary>,
    /// Why nothing can be asked here, if nothing can.
    pub unavailable: Option<String>,
    pub limits: Vec<Limit>,
}

/// A tool the agent used, or waits to use.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub name: String,
    pub input: Value,
    pub status: String,
    /// What undoing it names.
    pub call: Option<Uuid>,
    pub summary: Option<String>,
    pub problem: Option<String>,
    pub result: Value,
    pub can_undo: bool,
    pub approval: Option<Approval>,
}

/// One piece of a reply, in the order it was written.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// The reasoning, in summary.
    Thinking(String),
    /// Words in Markdown.
    Text(String),
    /// A tool being asked for, before the reply that asks is whole.
    Calling(String),
    Tool(Box<Step>),
}

/// One message of the person's and everything the agent did and said in answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    /// The run's.
    pub id: Uuid,
    pub prompt: String,
    pub status: String,
    pub problem: Option<String>,
    /// The limit that ended it, by name.
    pub stopped_by: Option<String>,
    pub created_at: i64,
    /// Credits used; `None` from a server that does not count them.
    pub cost_credits: Option<i64>,
    pub blocks: Vec<Block>,
    /// The reply being written now.
    pub live: Vec<Block>,
}

impl Turn {
    /// A message just sent, before the server shows anything of it.
    pub fn sent(id: Uuid, prompt: String, now_ms: i64) -> Self {
        Turn {
            id,
            prompt,
            status: "queued".into(),
            problem: None,
            stopped_by: None,
            created_at: now_ms,
            cost_credits: None,
            blocks: vec![],
            live: vec![],
        }
    }

    /// May still do something.
    pub fn going(&self) -> bool {
        going(&self.status)
    }

    /// The words of the answer, as copied.
    pub fn words(&self) -> String {
        let said: Vec<&str> = self
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        said.join("\n\n")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chat {
    pub id: Uuid,
    /// Oldest first.
    pub turns: Vec<Turn>,
    /// The most one batch of approvals covers.
    pub batch: i64,
}

fn parse_summary(v: &Value) -> Option<ChatSummary> {
    Some(ChatSummary {
        id: id_of(&v["id"])?,
        title: text(&v["title"])?,
        status: text(&v["status"])?,
        used_at: v["used_at"].as_i64()?,
    })
}

fn parse_chats(v: &Value) -> Option<Chats> {
    Some(Chats {
        chats: list(&v["chats"], parse_summary)?,
        unavailable: text(&v["unavailable"]),
        limits: list(&v["limits"], parse_limit)?,
    })
}

fn parse_step(v: &Value) -> Option<Step> {
    let approval = match &v["approval"] {
        Value::Null => None,
        asked => Some(parse_approval(asked)?),
    };
    Some(Step {
        name: text(&v["name"])?,
        input: v["input"].clone(),
        status: text(&v["status"])?,
        call: id_of(&v["call"]),
        summary: text(&v["summary"]),
        problem: text(&v["problem"]),
        result: v["result"].clone(),
        can_undo: v["can_undo"].as_bool().unwrap_or(false),
        approval,
    })
}

/// A kind of block this build does not know is passed over, not a reason to show nothing.
fn parse_blocks(v: &Value) -> Option<Vec<Block>> {
    let mut out = vec![];
    for block in v.as_array()? {
        let said = || text(&block["text"]);
        out.push(match block["type"].as_str()? {
            "thinking" => Block::Thinking(said()?),
            "text" => Block::Text(said()?),
            "calling" => Block::Calling(text(&block["name"])?),
            "tool" => Block::Tool(Box::new(parse_step(block)?)),
            _ => continue,
        });
    }
    Some(out)
}

fn parse_turn(v: &Value) -> Option<Turn> {
    Some(Turn {
        id: id_of(&v["id"])?,
        prompt: text(&v["prompt"])?,
        status: text(&v["status"])?,
        problem: problem(&v["problem"]),
        stopped_by: text(&v["stopped_by"]),
        created_at: v["created_at"].as_i64()?,
        cost_credits: v["cost_credits"].as_i64(),
        blocks: parse_blocks(&v["blocks"])?,
        live: parse_blocks(&v["live"])?,
    })
}

fn parse_chat(v: &Value) -> Option<Chat> {
    Some(Chat {
        id: id_of(&v["id"])?,
        turns: list(&v["turns"], parse_turn)?,
        batch: v["batch"].as_i64()?,
    })
}

impl ApiClient {
    /// `GET /workspaces/{id}/ai/chats`.
    pub fn ai_chats(&self) -> impl Future<Output = Result<Chats, String>> + use<> {
        let me = self.clone();
        async move {
            let j = me.call(Method::GET, me.ai("/chats"), None).await?;
            parse_chats(&j).ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }

    /// `GET .../ai/chats/{chat}`.
    pub fn ai_chat(&self, chat: Uuid) -> impl Future<Output = Result<Chat, String>> + use<> {
        let me = self.clone();
        async move {
            let path = me.ai(&format!("/chats/{chat}"));
            let j = me.call(Method::GET, path, None).await?;
            parse_chat(&j).ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }

    /// `POST .../ai/runs` as a message of a chat (`None`: a new one). Answers the run and its
    /// chat.
    pub fn ai_send(
        &self,
        prompt: String,
        chat: Option<Uuid>,
    ) -> impl Future<Output = Result<(Uuid, Uuid), String>> + use<> {
        let me = self.clone();
        async move {
            let mut body = json!({ "prompt": prompt });
            if let Some(chat) = chat {
                body["chat"] = json!(chat);
            }
            let j = me.call(Method::POST, me.ai("/runs"), Some(body)).await?;
            id_of(&j["id"])
                .zip(id_of(&j["chat"]))
                .ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_chat_with_its_steps_and_refuses_what_it_cannot() {
        let id = Uuid::from_u128(1);
        let j = json!({
            "id": id, "batch": 50,
            "turns": [{
                "id": id, "prompt": "p", "status": "waiting", "problem": null,
                "stopped_by": null, "created_at": 1, "cost_micro_usd": 2, "cost_credits": 1,
                "blocks": [
                    {"type": "thinking", "text": "hm"},
                    {"type": "text", "text": "One"},
                    {"type": "tool", "name": "search_issues", "input": {"query": "x"},
                     "status": "done", "result": {"total": 0, "issues": []}},
                    {"type": "tool", "name": "delete_issue", "input": {}, "status": "waiting",
                     "call": id, "approval": {
                        "id": id, "why": "destructive", "summary": "s",
                        "effect": "destructive", "run_id": id, "requested_for": id,
                        "requested_name": null, "expires_at": 9, "hidden": false,
                    }},
                    {"type": "something new"},
                    {"type": "text", "text": "Two"},
                ],
                "live": [{"type": "calling", "name": "comment"}],
            }],
        });
        let chat = parse_chat(&j).unwrap();
        let turn = &chat.turns[0];
        assert!(turn.going());
        assert_eq!(turn.words(), "One\n\nTwo");
        assert_eq!(turn.blocks.len(), 5);
        let Block::Tool(waiting) = &turn.blocks[3] else {
            panic!("the step that waits");
        };
        assert_eq!(waiting.approval.as_ref().map(|a| a.id), Some(id));
        assert_eq!(turn.live, [Block::Calling("comment".into())]);
        let mut broken = j.clone();
        broken["turns"][0]["blocks"][3]["approval"]["id"] = json!("not an id");
        assert!(
            parse_chat(&broken).is_none(),
            "an approval is not half shown"
        );
        let listed = json!({
            "chats": [{"id": id, "title": "t", "status": "done", "used_at": 1}],
            "unavailable": null, "limits": [],
        });
        assert_eq!(parse_chats(&listed).unwrap().chats.len(), 1);
        assert!(parse_chats(&Value::Null).is_none());
    }
}
