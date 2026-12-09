//! The filter cases the server runs too (`crates/rules/cases/filter.json`). Where the two answer
//! differently, a case names each answer.
use super::{Facts, Filter, Lookup, choices_of, implicit_subscriptions, merge_overrides};
use model::*;
use serde_json::Value as J;
use sync_client::ClientCore;
use uuid::Uuid;

#[test]
fn shared_filter_cases() {
    let file: J = serde_json::from_str(include_str!("../../../rules/cases/filter.json"))
        .expect("the case file");
    let me: Uuid = serde_json::from_value(file["me"].clone()).expect("me");
    let mut core = ClientCore::new(Uuid::from_u128(5), me, Uuid::from_u128(6));
    let rows: Vec<Row> = serde_json::from_value(file["rows"].clone()).expect("rows");
    for row in rows {
        core.pool.set(row);
    }
    let lookup = Lookup::build(&core);
    let mine = merge_overrides(
        implicit_subscriptions(&core.pool, me),
        &choices_of(&core.pool, me),
    );
    lookup.facts.set(Facts::read(&core.pool, mine));
    let today = file["today"].as_i64().expect("today");
    let names = file["issues"].as_object().expect("issues");
    let mut wrong = vec![];
    for case in file["cases"].as_array().expect("cases") {
        let filter = Filter::from_json(&case["filter"].to_string());
        let found: Vec<&str> = names
            .iter()
            .filter(|(_, id)| {
                let id: Uuid = serde_json::from_value((*id).clone()).expect("an id");
                let issue = core.pool.get(ModelKind::Issue, id).expect("an issue");
                filter.matches(issue, &lookup, today)
            })
            .map(|(name, _)| name.as_str())
            .collect();
        let expected = case.get("desktop").unwrap_or(&case["holds"]);
        let expected: String = serde_json::from_value::<Vec<String>>(expected.clone())
            .expect("names")
            .concat();
        if expected != found.concat() {
            wrong.push(format!("{}: {found:?}", case["name"]));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
