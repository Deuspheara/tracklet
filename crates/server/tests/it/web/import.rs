//! Importing, measuring and exporting a file.
use super::*;

#[sqlx::test(migrations = "../../migrations")]
async fn a_file_is_imported_measured_and_exported(pool: PgPool) {
    let db = pool.clone();
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let import = format!("{}/import", s.base);
    let csv = "Title,Status,Priority,Estimate,Labels,Due Date\n\
               First,Done,Urgent,3,\"bug, new\",2026-03-31\n\
               =HYPERLINK(1),Nowhere,High,x,bug,31/03/2026\n\
               ,Todo,,,,\n";
    let body = |dry_run: bool| json!({ "team_id": s.team, "csv": csv, "dry_run": dry_run });
    let report = s.ada.send(Method::POST, &import, body(true)).await;
    assert_eq!((&report["rows"], &report["ready"]), (&json!(3), &json!(2)));
    assert_eq!(report["columns"][0], "title");
    assert_eq!(report["new_labels"], json!(["bug", "new"]));
    // The status, the estimate, the date and the missing title.
    assert_eq!(report["problems"].as_array().unwrap().len(), 4, "{report}");
    let list = format!("{}/issues", s.base);
    assert_eq!(s.ada.get(&list).await["total"], 0);
    let marked = async || -> Vec<String> {
        sqlx::query_scalar("SELECT row_id::text FROM outside_rows")
            .fetch_all(&db)
            .await
            .unwrap()
    };
    assert!(marked().await.is_empty(), "a dry run writes nothing");

    let done = s.ada.send(Method::POST, &import, body(false)).await;
    assert_eq!(done["created"].as_array().unwrap().len(), 2);
    // A file can be a forge's export: its issues are remembered as text from outside.
    let held = marked().await;
    let created = done["created"].as_array().unwrap();
    assert!(
        created.iter().all(|id| held.contains(&text(id))),
        "{held:?}"
    );
    let listed = s.ada.get(&list).await;
    assert_eq!(listed["total"], 2);
    // A second file lands before the first's issues, in its own order.
    let more = json!({ "team_id": s.team, "csv": "title\nA\nB\nC\n", "dry_run": false });
    let second = s.ada.send(Method::POST, &import, more).await;
    let manual = url::form_urlencoded::byte_serialize(
        json!({ "grouping": "None", "ordering": "Manual" })
            .to_string()
            .as_bytes(),
    )
    .collect::<String>();
    let ordered = s.ada.get(&format!("{list}?display={manual}")).await;
    let titles: Vec<&J> = ordered["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| &i["title"])
        .collect();
    assert_eq!(titles[..3], [&json!("A"), &json!("B"), &json!("C")]);
    for id in second["created"].as_array().unwrap() {
        let path = format!("{list}/{}", text(id));
        s.ada.call(Method::DELETE, &path, None).await;
    }

    let insights = s
        .ada
        .get(&format!("{}/insights?by=Priority&measure=estimate", s.base))
        .await;
    assert_eq!(
        (&insights["issues"], &insights["value"]),
        (&json!(2), &json!(3.0))
    );
    assert_eq!(insights["bars"][0]["name"], "Urgent");
    // A date far ahead is brought back to tomorrow.
    let ahead = s
        .ada
        .get(&format!("{}/insights?today=1000000", s.base))
        .await;
    let last = ahead["trend"].as_array().unwrap().last().unwrap()["start"].clone();
    assert!(last.as_i64().unwrap() < 100_000, "{last}");
    // A second grouping cuts each bar into parts that add up to it.
    let stacked = s
        .ada
        .get(&format!("{}/insights?by=Priority&segment=Status", s.base))
        .await;
    let first = &stacked["bars"][0];
    assert_eq!(first["parts"][0]["issues"], first["issues"], "{stacked}");
    let known = stacked["segments"].as_array().unwrap();
    assert!(
        known.iter().any(|g| g["key"] == first["parts"][0]["key"]),
        "{stacked}"
    );
    // Medians do not add up, so they are not cut.
    let medians = s
        .ada
        .get(&format!(
            "{}/insights?by=Priority&segment=Status&measure=lead_time",
            s.base
        ))
        .await;
    assert_eq!(medians["segments"], json!([]));
    let by_label = s.ada.get(&format!("{}/insights?by=Label", s.base)).await;
    assert_eq!(by_label["bars"][0]["issues"], 2, "{by_label}");
    let trend = insights["trend"].as_array().unwrap();
    assert_eq!(trend.last().unwrap()["created"], 2);

    let file = s
        .ada
        .request(Method::GET, &format!("{}/export", s.base), None)
        .await;
    assert_eq!(file.headers()["content-type"], "text/csv; charset=utf-8");
    let file = file.text().await.unwrap();
    assert!(file.starts_with("\"ID\",\"Team\",\"Title\""), "{file}");
    // What would run in a spreadsheet is written so that it does not.
    assert!(file.contains("\"'=HYPERLINK(1)\""), "{file}");
    assert!(file.contains("\"2026-03-31\""), "{file}");

    // A date far ahead is brought back to tomorrow here too: nothing due later is overdue.
    let later = text(&done["created"][1]);
    s.ada
        .send(
            Method::PATCH,
            &format!("{list}/{later}"),
            json!({ "due_on": 99_999 }),
        )
        .await;
    let overdue = "today=1000000&filter=%7B%22overdue%22%3Atrue%7D";
    assert_eq!(s.ada.get(&format!("{list}?{overdue}")).await["total"], 0);
    let file = s
        .ada
        .request(Method::GET, &format!("{}/export?{overdue}", s.base), None)
        .await;
    let file = file.text().await.unwrap();
    assert!(!file.contains("HYPERLINK"), "{file}");

    // A project's course, day by day.
    let project = s
        .ada
        .send(
            Method::POST,
            &format!("{}/records", s.base),
            json!({ "writes": [{ "action": "insert", "model": "project", "fields": { "name": "P", "summary": "", "color": "#000000" } }] }),
        )
        .await;
    let id = text(&project["ids"][0]);
    let issue = text(&done["created"][0]);
    s.ada
        .send(
            Method::PATCH,
            &format!("{list}/{issue}"),
            json!({ "project_id": id }),
        )
        .await;
    let course = s
        .ada
        .get(&format!("{}/progress?project={id}", s.base))
        .await;
    let today = course["days"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(
        (&today["scope"], &today["completed"]),
        (&json!(1), &json!(1))
    );
}
