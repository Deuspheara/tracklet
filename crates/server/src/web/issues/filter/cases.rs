//! The filter cases the desktop app runs too (`crates/rules/cases/filter.json`). Where the two
//! answer differently, a case names each answer.
use super::facts::Rows;
use super::{Context, Facts, Filter};
use model::*;
use serde_json::Value as J;
use std::collections::HashMap;
use uuid::Uuid;

struct World {
    rows: Vec<Row>,
    me: Uuid,
}

impl Rows for World {
    fn rows(&self, model: ModelKind) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(move |r| r.model == model)
    }

    fn row(&self, model: ModelKind, id: Uuid) -> Option<&Row> {
        Rows::rows(self, model).find(|r| r.id == id)
    }

    fn own(&self, model: ModelKind) -> impl Iterator<Item = &Row> {
        Rows::rows(self, model).filter(|r| r.id_field("user_id") == Some(self.me))
    }
}

#[test]
fn shared_filter_cases() {
    let file: J = serde_json::from_str(include_str!("../../../../../rules/cases/filter.json"))
        .expect("the case file");
    let world = World {
        rows: serde_json::from_value(file["rows"].clone()).expect("rows"),
        me: serde_json::from_value(file["me"].clone()).expect("me"),
    };
    let today = file["today"].as_i64().expect("today");
    let facts = Facts::read(&world);
    let state_kinds: HashMap<Uuid, i64> = Rows::rows(&world, ModelKind::WorkflowState)
        .map(|s| (s.id, s.int("kind")))
        .collect();
    let state_since: HashMap<Uuid, i64> = Rows::rows(&world, ModelKind::IssueActivity)
        .filter_map(|r| Some((r.id_field("issue_id")?, r.int("state_since"))))
        .collect();
    let context = Context {
        me: world.me,
        now_ms: today * 86_400_000,
        today,
        state_kinds: &state_kinds,
        state_since: &state_since,
        facts: &facts,
    };
    let names = file["issues"].as_object().expect("issues");
    let mut wrong = vec![];
    for case in file["cases"].as_array().expect("cases") {
        let filter = Filter::parse(&case["filter"].to_string()).expect("a filter");
        let found: Vec<&str> = names
            .iter()
            .filter(|(_, id)| {
                let id: Uuid = serde_json::from_value((*id).clone()).expect("an id");
                let issue = world.row(ModelKind::Issue, id).expect("an issue");
                filter.matches(issue, &context)
            })
            .map(|(name, _)| name.as_str())
            .collect();
        let expected = case.get("server").unwrap_or(&case["holds"]);
        if *expected != serde_json::json!(found) {
            wrong.push(format!("{}: {found:?}", case["name"]));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
