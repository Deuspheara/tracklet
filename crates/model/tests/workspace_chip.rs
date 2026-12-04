//! The branch chip (`workspace_chip`) against the cases every client checks its own against.
use model::*;
use serde_json::Value as J;

fn row(model: ModelKind, n: u128, fields: &[(&str, Value)]) -> Row {
    let fields: Fields = fields
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    Row::new(model, Uuid::from_u128(n), fields)
}

#[test]
fn every_case_reads_as_written() {
    let cases: J = serde_json::from_str(include_str!("workspace_chip_cases.json")).unwrap();
    for case in cases["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let w = &case["workspace"];
        let workspace = row(
            ModelKind::IssueWorkspace,
            1,
            &[
                ("branch", Value::Str(w["branch"].as_str().unwrap().into())),
                ("repo", Value::Str(w["repo"].as_str().unwrap().into())),
                ("status", Value::Int(w["status"].as_i64().unwrap())),
            ],
        );
        let links: Vec<Row> = case["links"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let forge = l["forge"].as_str().unwrap();
                let model = if forge == "github" {
                    ModelKind::GitLink
                } else {
                    ModelKind::ExternalLink
                };
                let mut fields = vec![
                    ("kind", Value::Int(l["kind"].as_i64().unwrap())),
                    ("state", Value::Int(l["state"].as_i64().unwrap())),
                    ("repo", Value::Str(l["repo"].as_str().unwrap().into())),
                    (
                        "reference",
                        Value::Str(l["reference"].as_str().unwrap().into()),
                    ),
                    (
                        "source_updated_at",
                        Value::Int(l["updated"].as_i64().unwrap()),
                    ),
                ];
                if model == ModelKind::ExternalLink {
                    fields.push(("provider", Value::Str(forge.into())));
                }
                row(model, 100 + i as u128, &fields)
            })
            .collect();
        let refs: Vec<&Row> = links.iter().collect();
        let (chip, link) = workspace_chip(&workspace, &refs);
        assert_eq!(chip.code(), case["chip"].as_str().unwrap(), "{name}");
        assert_eq!(chip.label(), case["label"].as_str().unwrap(), "{name}");
        let index = link.map(|l| links.iter().position(|x| x.id == l.id).unwrap());
        assert_eq!(index, case["link"].as_u64().map(|i| i as usize), "{name}");
    }
}
