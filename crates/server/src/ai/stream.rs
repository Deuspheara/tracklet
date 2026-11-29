//! A streamed reply of the Messages API, put back together as it arrives: the same blocks a
//! whole reply holds, and what there is of them so far for whoever watches.
//!
//! Owns: `Assembly`.
//! Not allowed: IO; changing a block beyond adding what the stream sends for it.
use serde_json::{Map, Value as J, json};

#[derive(Default)]
pub(super) struct Assembly {
    /// Bytes of a line not yet ended.
    held: Vec<u8>,
    blocks: Vec<J>,
    /// The input of a tool call, as the pieces of text it is sent in.
    inputs: Vec<String>,
    model: String,
    stop_reason: String,
    usage: Map<String, J>,
    /// The stream said it is over.
    pub(super) ended: bool,
}

impl Assembly {
    /// Take the next bytes. Answers an error the stream reported, as `(kind, message)`.
    pub(super) fn take(&mut self, bytes: &[u8]) -> Result<(), (String, String)> {
        self.held.extend_from_slice(bytes);
        while let Some(end) = self.held.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.held.drain(..=end).collect();
            let Some(data) = line.strip_prefix(b"data:") else {
                continue;
            };
            let Ok(event) = serde_json::from_slice::<J>(data) else {
                continue;
            };
            self.event(&event)?;
        }
        Ok(())
    }

    fn event(&mut self, event: &J) -> Result<(), (String, String)> {
        let index = event["index"]
            .as_u64()
            .and_then(|i| usize::try_from(i).ok());
        match event["type"].as_str().unwrap_or_default() {
            "message_start" => {
                let message = &event["message"];
                self.model = message["model"].as_str().unwrap_or_default().to_string();
                self.count(&message["usage"]);
            }
            "content_block_start" => {
                self.blocks.push(event["content_block"].clone());
                self.inputs.push(String::new());
            }
            "content_block_delta" => {
                let Some(at) = index.filter(|at| *at < self.blocks.len()) else {
                    return Ok(());
                };
                let delta = &event["delta"];
                let (field, piece) = match delta["type"].as_str().unwrap_or_default() {
                    "text_delta" => ("text", &delta["text"]),
                    "thinking_delta" => ("thinking", &delta["thinking"]),
                    "signature_delta" => ("signature", &delta["signature"]),
                    "input_json_delta" => {
                        self.inputs[at]
                            .push_str(delta["partial_json"].as_str().unwrap_or_default());
                        return Ok(());
                    }
                    _ => return Ok(()),
                };
                let mut whole = self.blocks[at][field]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                whole.push_str(piece.as_str().unwrap_or_default());
                self.blocks[at][field] = J::String(whole);
            }
            "content_block_stop" => {
                let Some(at) = index.filter(|at| *at < self.blocks.len()) else {
                    return Ok(());
                };
                if !self.inputs[at].is_empty() {
                    let input = serde_json::from_str(&self.inputs[at]).map_err(|_| {
                        (
                            "invalid".to_string(),
                            "a tool call did not arrive whole".to_string(),
                        )
                    })?;
                    self.blocks[at]["input"] = input;
                }
            }
            "message_delta" => {
                if let Some(why) = event["delta"]["stop_reason"].as_str() {
                    self.stop_reason = why.to_string();
                }
                self.count(&event["usage"]);
            }
            "message_stop" => self.ended = true,
            "error" => {
                let error = &event["error"];
                let text = |v: &J| v.as_str().unwrap_or_default().to_string();
                return Err((text(&error["type"]), text(&error["message"])));
            }
            _ => {}
        }
        Ok(())
    }

    /// Later counts replace earlier ones: the stream sends running totals.
    fn count(&mut self, usage: &J) {
        for (key, value) in usage.as_object().into_iter().flatten() {
            if !value.is_null() {
                self.usage.insert(key.clone(), value.clone());
            }
        }
    }

    /// What there is to show so far: reasoning, words and the names of the tools being called.
    pub(super) fn so_far(&self) -> Vec<J> {
        self.blocks
            .iter()
            .filter_map(|b| match b["type"].as_str()? {
                "thinking" => Some(json!({ "type": "thinking", "thinking": b["thinking"] })),
                "text" => Some(json!({ "type": "text", "text": b["text"] })),
                "tool_use" => Some(json!({ "type": "tool_use", "name": b["name"] })),
                _ => None,
            })
            .collect()
    }

    /// The reply as a whole one would have been sent.
    pub(super) fn whole(self) -> J {
        // A fallback block names who took over: the model named at the start did not answer.
        let answered = self
            .blocks
            .iter()
            .rev()
            .filter(|b| b["type"] == "fallback")
            .find_map(|b| b["to"]["model"].as_str())
            .map_or(self.model.clone(), str::to_string);
        json!({
            "model": answered,
            "stop_reason": self.stop_reason,
            "content": self.blocks,
            "usage": self.usage,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn events(all: &[J]) -> String {
        all.iter()
            .map(|e| format!("event: {}\ndata: {e}\n\n", e["type"].as_str().unwrap_or("")))
            .collect()
    }

    #[test]
    fn a_reply_is_put_together_however_the_bytes_are_cut() {
        let text = events(&[
            json!({"type":"message_start","message":{"model":"m","usage":{"input_tokens":10,"output_tokens":1}}}),
            json!({"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}),
            json!({"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"Looking — "}}),
            json!({"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"é"}}),
            json!({"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"sig"}}),
            json!({"type":"content_block_stop","index":0}),
            json!({"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"t1","name":"search_issues","input":{}}}),
            json!({"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"{\"team\":"}}),
            json!({"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"\"ENG\"}"}}),
            json!({"type":"content_block_stop","index":1}),
            json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":42}}),
            json!({"type":"message_stop"}),
        ]);
        for size in [1, 7, text.len()] {
            let mut assembly = Assembly::default();
            for piece in text.as_bytes().chunks(size) {
                assembly.take(piece).unwrap();
            }
            assert!(assembly.ended);
            assert_eq!(assembly.so_far()[0]["thinking"], "Looking — é");
            let reply = assembly.whole();
            assert_eq!(reply["stop_reason"], "tool_use");
            assert_eq!(reply["content"][0]["signature"], "sig");
            assert_eq!(reply["content"][1]["input"], json!({"team": "ENG"}));
            assert_eq!(
                reply["usage"],
                json!({"input_tokens": 10, "output_tokens": 42})
            );
        }
    }

    #[test]
    fn an_error_in_the_stream_is_said() {
        let text =
            events(&[json!({"type":"error","error":{"type":"overloaded_error","message":"busy"}})]);
        let said = Assembly::default().take(text.as_bytes()).unwrap_err();
        assert_eq!(said, ("overloaded_error".to_string(), "busy".to_string()));
    }

    #[test]
    fn a_fallback_names_who_answered() {
        let mut assembly = Assembly::default();
        let text = events(&[
            json!({"type":"message_start","message":{"model":"asked","usage":{}}}),
            json!({"type":"content_block_start","index":0,"content_block":{"type":"fallback","from":{"model":"asked"},"to":{"model":"other"}}}),
            json!({"type":"content_block_stop","index":0}),
        ]);
        assembly.take(text.as_bytes()).unwrap();
        assert_eq!(assembly.whole()["model"], "other");
    }
}
