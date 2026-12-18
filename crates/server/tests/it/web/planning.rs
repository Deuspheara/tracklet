//! Cycles, triage, teams, the frame of the app, generic records and the committed row types.
use super::*;

#[sqlx::test(migrations = "../../migrations")]
async fn cycles_are_listed_with_their_progress(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let today = today();
    // Began yesterday, two weeks long.
    let (first, last) = (today - 1, today + 12);
    let made = s
        .ada
        .send(
            Method::POST,
            &format!("{}/records", s.base),
            json!({ "writes": [{ "action": "insert", "model": "cycle", "fields": { "team_id": s.team, "number": 1, "name": "First", "starts_at": first, "ends_at": last } }] }),
        )
        .await;
    let cycle = text(&made["ids"][0]);
    let issue = s.issue("In it", 0).await;
    s.ada
        .send(
            Method::PATCH,
            &format!("{}/issues/{}", s.base, text(&issue["id"])),
            json!({ "cycle_id": cycle, "state_id": s.state("In Progress").await }),
        )
        .await;
    let path = format!("{}/cycles?team={}", s.base, s.team);
    let listed = s.ada.get(&path).await;
    assert_eq!(listed[0]["name"], "First");
    assert_eq!(listed[0]["progress"], json!({ "total": 1, "done": 0 }));
    assert_eq!(listed[0]["started"], 1);
    assert_eq!(listed[0]["points"], json!({ "total": 0, "done": 0 }));

    // What is left moves into a cycle that follows, made for it.
    let act = |path: String| format!("{}/cycles/{path}", s.base);
    let rolled = s
        .ada
        .send(Method::POST, &act(format!("{cycle}/rollover")), json!({}))
        .await;
    assert_eq!(
        (&rolled["name"], &rolled["moved"]),
        (&json!("Cycle 2"), &json!(1))
    );
    let listed = s.ada.get(&path).await;
    assert_eq!(
        (&listed[1]["starts_on"], &listed[1]["ends_on"]),
        (&json!(last + 1), &json!(last + 14))
    );
    assert_eq!(listed[1]["progress"]["total"], 1);
    let (status, _) = s
        .ada
        .call(
            Method::POST,
            &act(format!("{cycle}/rollover")),
            Some(json!({})),
        )
        .await;
    assert_eq!(status, 400);

    // Started early, the next one cuts the running one short.
    let next = text(&rolled["cycle_id"]);
    let start = act(format!("{next}/start"));
    // A date that cannot be the caller's own writes nothing.
    for far in [0, today - 30, today + 5] {
        let (status, _) = s
            .ada
            .call(Method::POST, &start, Some(json!({ "today": far })))
            .await;
        assert_eq!(status, 400, "{far}");
    }
    let (status, _) = s
        .ada
        .call(Method::POST, &start, Some(json!({ "today": first })))
        .await;
    assert_eq!(status, 400);
    let (status, _) = s
        .ada
        .call(Method::POST, &start, Some(json!({ "today": today })))
        .await;
    assert_eq!(status, 204);
    let listed = s.ada.get(&path).await;
    assert_eq!(listed[0]["ends_on"], today - 1);
    assert_eq!(listed[1]["starts_on"], today);
}

/// What the frame of the app shows is what the screens behind it list.
async fn frame_agrees(who: &Browser<'_>, base: &str, team: &str) -> J {
    let shell = who.get(&format!("{base}/shell")).await;
    let inbox = who.get(&format!("{base}/inbox")).await;
    assert_eq!(shell["unread"], inbox["unread"], "{shell}");
    let queue = who.get(&format!("{base}/teams/{team}/triage")).await;
    if queue["enabled"] == true {
        let waiting = queue["waiting"].as_array().unwrap().len();
        assert_eq!(shell["triage"][team], waiting, "{shell}");
    } else {
        assert!(shell["triage"][team].is_null(), "{shell}");
    }
    shell
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_frame_of_the_app_is_counted_in_one_answer(pool: PgPool) {
    let srv = serve(pool).await;
    let (s, alan, _) = two_teams(&srv).await;
    let empty = frame_agrees(&alan, &s.base, &s.team).await;
    assert_eq!(
        empty,
        json!({ "unread": 0, "triage": {}, "drafts": 0, "views": [] })
    );

    let me = alan.get("/session").await["account"]["id"].clone();
    let records = format!("{}/records", s.base);
    let writes = json!({ "writes": [
        { "action": "insert", "model": "view",
          "fields": { "name": "Mine alone", "owner_id": me, "shared": false, "filter": "{}" } },
        { "action": "insert", "model": "saved_draft",
          "fields": { "user_id": me, "data": "{}", "updated_at": 1 } },
    ] });
    alan.send(Method::POST, &records, writes).await;
    // Assigned by someone else: unread in his inbox.
    let made = s.issue("For Alan", 0).await;
    s.ada
        .send(
            Method::PATCH,
            &format!("{}/issues/{}", s.base, text(&made["id"])),
            json!({ "assignee_id": me }),
        )
        .await;
    let shell = frame_agrees(&alan, &s.base, &s.team).await;
    assert_eq!(shell["unread"], 1, "{shell}");
    assert_eq!(shell["drafts"], 1, "{shell}");
    assert_eq!(shell["views"][0]["name"], "Mine alone", "{shell}");
    // Nobody else is told of his view or his draft.
    let hers = frame_agrees(&s.ada, &s.base, &s.team).await;
    assert_eq!(hers["views"], json!([]), "{hers}");
    assert_eq!(hers["drafts"], 0, "{hers}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn triaged_issues_wait_until_someone_decides(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let records = format!("{}/records", s.base);
    let issue = s.issue("From outside", 0).await;
    let writes = json!({ "writes": [
        { "action": "put", "model": "team_triage", "fields": { "team_id": s.team, "enabled": true, "require_priority": true } },
        { "action": "put", "model": "issue_triage", "fields": { "team_id": s.team, "issue_id": issue["id"] } },
    ] });
    s.ada.send(Method::POST, &records, writes).await;
    let queue = format!("{}/teams/{}/triage", s.base, s.team);
    let listed = s.ada.get(&queue).await;
    assert_eq!(listed["waiting"][0]["issue"]["title"], "From outside");
    let counted = frame_agrees(&s.ada, &s.base, &s.team).await;
    assert_eq!(counted["triage"][&s.team], 1);
    let list = format!("{}/issues", s.base);
    assert_eq!(s.ada.get(&list).await["total"], 0);

    let decide = format!("{list}/{}/triage", text(&issue["id"]));
    let put_off = s
        .ada
        .send(
            Method::POST,
            &decide,
            json!({ "action": "snooze", "days": 2 }),
        )
        .await;
    assert_eq!(put_off["issue"]["title"], "From outside");
    let listed = s.ada.get(&queue).await;
    assert_eq!(
        (&listed["waiting"], &listed["snoozed"]),
        (&json!([]), &json!(1))
    );
    // Put off: not counted.
    let counted = frame_agrees(&s.ada, &s.base, &s.team).await;
    assert_eq!(counted["triage"][&s.team], 0);

    let (status, refused) = s
        .ada
        .call(Method::POST, &decide, Some(json!({ "action": "decline" })))
        .await;
    assert_eq!(status, 400, "{refused}");
    let path = format!("{list}/{}", text(&issue["id"]));
    s.ada
        .send(Method::PATCH, &path, json!({ "priority": 2 }))
        .await;
    let why = json!({ "action": "decline", "comment": [{ "kind": "paragraph", "spans": [{ "text": "Not ours" }] }] });
    let declined = s.ada.send(Method::POST, &decide, why).await;
    assert_eq!(declined["issue"]["state_id"], s.state("Canceled").await);
    assert_eq!(
        declined["comments"][0]["lines"][0]["spans"][0]["text"],
        "Not ours"
    );
    assert_eq!(s.ada.get(&list).await["total"], 1);

    // Deleted issues are listed for restoring.
    s.ada.call(Method::DELETE, &path, None).await;
    let archive = s
        .ada
        .get(&format!("{}/teams/{}/archive", s.base, s.team))
        .await;
    assert_eq!(archive["deleted"][0]["issue"]["title"], "From outside");
    assert_eq!(archive["kept_days"], 30);
}

#[test]
fn the_committed_row_types_are_the_models() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/web/src/api/records.gen.ts"
    );
    assert_eq!(
        std::fs::read_to_string(path).unwrap_or_default(),
        server::web::records::typescript::types(),
        "run `bun run api` in apps/web"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn records_are_read_and_written_with_the_engines_rules(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let records = format!("{}/records", s.base);
    let write = |writes: J| json!({ "writes": writes });
    let made = s
        .ada
        .send(
            Method::POST,
            &records,
            write(json!([
                { "action": "insert", "model": "cycle",
                  "fields": { "team_id": s.team, "name": "First", "starts_at": 100, "ends_at": 113 } },
                { "action": "insert", "model": "document",
                  "fields": { "team_id": s.team, "title": "Notes",
                              "content": [{ "kind": "paragraph", "spans": [{ "text": "one" }] }] } },
                { "action": "put", "model": "team_estimate", "fields": { "team_id": s.team, "scale": 1 } },
            ])),
        )
        .await;
    let ids = made["ids"].as_array().unwrap();
    let cycles = s
        .ada
        .get(&format!("{records}/cycle?field=team_id&value={}", s.team))
        .await;
    // The engine numbers cycles; what was not said is filled in.
    assert_eq!(cycles["rows"][0]["number"], 1);
    assert_eq!(cycles["rows"][0]["id"], ids[0]);

    // Putting the same singleton again changes the one row.
    s.ada
        .send(
            Method::POST,
            &records,
            write(json!([{ "action": "put", "model": "team_estimate",
                           "fields": { "team_id": s.team, "scale": 2 } }])),
        )
        .await;
    let estimates = s.ada.get(&format!("{records}/team_estimate")).await;
    assert_eq!(estimates["rows"].as_array().unwrap().len(), 1);
    assert_eq!(estimates["rows"][0]["scale"], 2);

    // Several listings in one answer, in the order asked, each as it is asked alone.
    let of = format!("team_estimate,cycle:team_id:{},team_estimate", s.team);
    let many = s.ada.get(&format!("{records}?of={of}")).await;
    assert_eq!(many["listings"].as_array().unwrap().len(), 3);
    assert_eq!(many["listings"][0], estimates);
    assert_eq!(many["listings"][1], cycles);
    assert_eq!(many["listings"][2], estimates);
    for (of, expected) in [
        ("label,nothing".to_string(), 404),
        (format!("label:colour:{}", s.team), 400),
        ("cycle:team_id".to_string(), 400),
        ("cycle:team_id:soon".to_string(), 400),
        (vec!["label"; 21].join(","), 400),
    ] {
        let path = format!("{records}?of={of}");
        let (status, refused) = s.ada.call(Method::GET, &path, None).await;
        assert_eq!(status, expected, "{of}: {refused}");
    }

    // A text is replaced only from the version that stands.
    let document = format!("{records}/document?field=id&value={}", text(&ids[1]));
    let version = s.ada.get(&document).await["rows"][0]["content"]["version"].clone();
    let replace = |text: &str| {
        write(
            json!([{ "action": "text", "model": "document", "id": ids[1], "field": "content",
                       "lines": [{ "kind": "paragraph", "spans": [{ "text": text }] }],
                       "base_version": version }]),
        )
    };
    let written = s.ada.send(Method::POST, &records, replace("two")).await;
    assert_eq!(
        written["versions"][0],
        s.ada.get(&document).await["rows"][0]["content"]["version"]
    );
    let (status, _) = s
        .ada
        .call(Method::POST, &records, Some(replace("three")))
        .await;
    assert_eq!(status, 409);
    assert_eq!(
        s.ada.get(&document).await["rows"][0]["content"]["lines"][0]["spans"][0]["text"],
        "two"
    );

    // All or nothing, and the engine refuses what it refuses everyone.
    let (status, refused) = s
        .ada
        .call(
            Method::POST,
            &records,
            Some(write(json!([
                { "action": "insert", "model": "label", "fields": { "name": "Kept?", "color": "#fff" } },
                { "action": "insert", "model": "issue_history",
                  "fields": { "team_id": s.team, "issue_id": s.team, "field": "title" } },
            ]))),
        )
        .await;
    assert_eq!(status, 422, "{refused}");
    assert_eq!(
        s.ada.get(&format!("{records}/label")).await["rows"],
        json!([])
    );
    for (path, expected) in [
        ("nothing", 404),
        (
            "label?field=colour&value=00000000-0000-0000-0000-000000000000",
            400,
        ),
    ] {
        let (status, _) = s
            .ada
            .call(Method::GET, &format!("{records}/{path}"), None)
            .await;
        assert_eq!(status, expected, "{path}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn teams_are_created_with_their_statuses(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let made = s
        .ada
        .send(
            Method::POST,
            &format!("{}/teams", s.base),
            json!({ "name": "Design", "key": "des" }),
        )
        .await;
    assert_eq!(made["key"], "DES");
    let directory = s.ada.get(&format!("{}/directory", s.base)).await;
    let design = directory["teams"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == made["id"])
        .unwrap();
    assert_eq!(design["states"].as_array().unwrap().len(), 5);
    let (status, _) = s
        .ada
        .call(
            Method::POST,
            &format!("{}/teams", s.base),
            Some(json!({ "name": "Again", "key": "DES" })),
        )
        .await;
    assert_eq!(status, 400);
}

#[test]
fn the_committed_description_is_the_servers() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/web/openapi.json");
    let committed = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(
        committed,
        server::web::openapi_json(),
        "run `bun run api` in apps/web"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_far_date_starts_no_series(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let issue = s.issue("Water the plants", 2).await;
    let path = format!("{}/issues/{}/repeat", s.base, text(&issue["id"]));
    for far in [0, today() - 30, today() + 30] {
        let body = json!({ "unit": 1, "every": 1, "today": far });
        let (status, _) = s.ada.call(Method::POST, &path, Some(body)).await;
        assert_eq!(status, 400, "{far}");
    }
}
