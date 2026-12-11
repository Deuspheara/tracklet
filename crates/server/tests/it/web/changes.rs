//! What a reader is told changed: the change log, tagged answers, compression, copies in memory and what each read holds.
use super::*;

#[sqlx::test(migrations = "../../migrations")]
async fn changes_are_recorded_and_the_public_api_sees_them(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let made = s.issue("Fix sync", 3).await;
    let path = format!("{}/issues/{}", s.base, text(&made["id"]));
    let me = s.ada.get(&format!("{}/directory", s.base)).await["me"]["user_id"].clone();
    let done = s.state("Done").await;

    let changed = s
        .ada
        .send(
            Method::PATCH,
            &path,
            json!({ "state_id": done, "assignee_id": me, "due_on": 20_000 }),
        )
        .await;
    assert_eq!(changed["state_id"], done.as_str());
    assert_eq!(changed["due_on"], 20_000);
    // `null` clears; an absent field stays.
    let cleared = s
        .ada
        .send(Method::PATCH, &path, json!({ "assignee_id": null }))
        .await;
    assert!(cleared["assignee_id"].is_null());
    assert_eq!(cleared["due_on"], 20_000);

    let detail = s.ada.get(&path).await;
    let moved = detail["activity"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["field"] == "state_id")
        .expect("the move is recorded");
    assert_eq!(
        (moved["from"].as_str(), moved["to"].as_str()),
        (Some("Todo"), Some("Done"))
    );

    // The engine's rules apply: a status of nowhere is refused.
    let (status, _) = s
        .ada
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "state_id": "00000000-0000-0000-0000-000000000009" })),
        )
        .await;
    assert_eq!(status, 422);

    let (status, public) = srv
        .call(
            Method::GET,
            &format!(
                "/api/v1/issues/{}?workspace={}",
                text(&made["id"]),
                s.workspace
            ),
            Some(s.ada.token()),
            None,
        )
        .await;
    assert_eq!(status, 200);
    assert_eq!(public["state"]["name"], "Done");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_unchanged_read_is_answered_not_modified(pool: PgPool) {
    let srv = serve(pool).await;
    let (s, alan, other) = two_teams(&srv).await;
    let issue = s.issue("Held", 0).await;
    let id = text(&issue["id"]);
    let labels = format!("{}/records/label", s.base);
    let reads = [
        format!("{}/directory", s.base),
        format!("{}/issues?team={}", s.base, s.team),
        format!("{}/issues/{id}", s.base),
        format!("{}/inbox", s.base),
        format!("{}/shell", s.base),
        labels.clone(),
    ];
    let mut held = vec![];
    for path in &reads {
        let (status, tag, body) = conditional(&alan, path, "").await;
        assert_eq!(status, 200, "{path}");
        assert!(tag.starts_with("W/\""), "{path}: {tag}");
        assert!(!body.is_empty());
        let again = conditional(&alan, path, &tag).await;
        assert_eq!((again.0, &again.1), (304, &tag), "{path}");
        assert!(again.2.is_empty(), "{path}");
        // Nobody else's answer, nor another question's.
        assert_eq!(conditional(&s.ada, path, &tag).await.0, 200, "{path}");
        held.push(tag);
    }
    let asked_otherwise = format!("{}&limit=1", reads[1]);
    assert_eq!(conditional(&alan, &asked_otherwise, &held[1]).await.0, 200);
    // One of several tags is enough.
    let several = held.join(", ");
    assert_eq!(conditional(&alan, &reads[3], &several).await.0, 304);

    // A new title changes what shows it and leaves the rest standing.
    let path = format!("{}/issues/{id}", s.base);
    s.ada
        .send(Method::PATCH, &path, json!({ "title": "Renamed" }))
        .await;
    let (status, tag, body) = conditional(&alan, &reads[2], &held[2]).await;
    assert_eq!(status, 200);
    assert_ne!(tag, held[2]);
    assert!(String::from_utf8_lossy(&body).contains("Renamed"));
    assert_eq!(conditional(&alan, &reads[1], &held[1]).await.0, 200);
    assert_eq!(conditional(&alan, &labels, &held[5]).await.0, 304);

    // What the rows do not hold says nothing of when it changes: no tag.
    let changes = format!("{}/changes?since=0", s.base);
    assert_eq!(conditional(&alan, &changes, "").await.1, "");
    // Nor do refusals.
    let missing = format!("{}/issues/ENG-999", s.base);
    let refused = conditional(&alan, &missing, "").await;
    assert_eq!((refused.0, refused.1.as_str()), (404, ""));

    // Access changes: the same question gets another tag, even where the rows read are the same.
    let me = alan.get("/session").await["account"]["id"].clone();
    let records = format!("{}/records", s.base);
    let join = json!({ "writes": [
        { "action": "insert", "model": "membership",
          "fields": { "user_id": me, "team_id": other, "role": 1 } },
    ] });
    s.ada.send(Method::POST, &records, join).await;
    let (status, tag, _) = conditional(&alan, &labels, &held[5]).await;
    assert_eq!(status, 200);
    assert_ne!(tag, held[5]);
    // Removed from the workspace, nothing stands.
    let his = s
        .ada
        .get(&format!(
            "{records}/membership?field=user_id&value={}",
            text(&me)
        ))
        .await;
    let leave: Vec<J> = his["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| json!({ "action": "delete", "model": "membership", "id": m["id"] }))
        .collect();
    s.ada
        .send(Method::POST, &records, json!({ "writes": leave }))
        .await;
    assert_eq!(conditional(&alan, &labels, &tag).await.0, 403);
}

/// A client that takes Brotli or zstd is answered with it. (gzip, as before, is not asked for
/// here: this client undoes it and drops the header.)
#[sqlx::test(migrations = "../../migrations")]
async fn answers_are_compressed_as_the_client_accepts(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    for encoding in ["zstd", "br"] {
        let r = srv
            .http
            .get(format!("{}/api/web{}/directory", srv.base, s.base))
            .header(header::COOKIE, &s.ada.cookie)
            .header(header::ACCEPT_ENCODING, encoding)
            .send()
            .await
            .unwrap();
        let said = r.headers().get(header::CONTENT_ENCODING);
        assert_eq!(
            said.map(|e| e.as_bytes()),
            Some(encoding.as_bytes()),
            "{:?}",
            r.headers()
        );
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_copies_of_workspaces_stay_within_their_memory(pool: PgPool) {
    let roomy = serve(pool.clone()).await;
    let ada = seeded(&roomy).await;
    ada.ada.get(&format!("{}/directory", ada.base)).await;
    let (held, one) = roomy.state.web.cached();
    assert!(held == 1 && one > 1000, "{held} workspaces, {one} bytes");
    let mut workspaces = vec![ada.workspace.clone()];
    for n in 0..4 {
        let (status, made) = roomy
            .call(
                Method::POST,
                "/workspaces",
                Some(ada.ada.token()),
                Some(
                    json!({ "name": format!("More {n}"), "slug": format!("more-{n}"),
                             "team_name": "Team", "team_key": "TEA" }),
                ),
            )
            .await;
        assert_eq!(status, 200, "{made}");
        workspaces.push(text(&made["id"]));
    }

    // Room for two of them and a half.
    let limit = one * 5 / 2;
    let tight = support::replica(pool, |c| {
        c.dev_auth = true;
        c.read_cache_bytes = limit;
    })
    .await;
    let ada = sign_in(&tight, "ada@web.test").await;
    for round in 0..2 {
        for ws in &workspaces {
            let directory = ada.get(&format!("/workspaces/{ws}/directory")).await;
            assert_eq!(directory["teams"].as_array().unwrap().len(), 1);
            let (held, bytes) = tight.state.web.cached();
            assert!(bytes <= limit, "round {round}: {bytes} of {limit}");
            assert!((1..=2).contains(&held), "{held}");
        }
    }
    // What was dropped is loaded as it is now, and keeps up.
    let first = format!("/workspaces/{}", workspaces[0]);
    let label = json!({ "writes": [
        { "action": "insert", "model": "label", "fields": { "name": "Later", "color": "#fff" } },
    ] });
    ada.send(Method::POST, &format!("{first}/records"), label)
        .await;
    let labels = ada.get(&format!("{first}/records/label")).await;
    assert_eq!(labels["rows"][0]["name"], "Later");

    // A workspace larger than the limit alone is served and kept while it is the one read.
    let none = support::replica(tight.state.pg.clone(), |c| {
        c.dev_auth = true;
        c.read_cache_bytes = 0;
    })
    .await;
    let ada = sign_in(&none, "ada@web.test").await;
    for ws in &workspaces[..2] {
        ada.get(&format!("/workspaces/{ws}/directory")).await;
        assert_eq!(none.state.web.cached().0, 1);
    }

    // At start, those changed last are loaded.
    let started = support::replica(none.state.pg.clone(), |_| {}).await;
    server::web::warm(started.state.clone(), 3).await;
    assert_eq!(started.state.web.cached().0, 3);
}

#[sqlx::test(migrations = "../../migrations")]
async fn changes_name_the_rows_and_never_one_the_reader_cannot_read(pool: PgPool) {
    let srv = serve(pool).await;
    let (s, alan, other) = two_teams(&srv).await;
    let issues = format!("{}/issues", s.base);
    let seen = s.issue("Shared", 0).await;
    let records = format!("{}/records", s.base);
    let view = json!({ "writes": [
        { "action": "insert", "model": "view",
          "fields": { "name": "Everyone's", "filter": "", "shared": true } },
    ] });
    let made = s.ada.send(Method::POST, &records, view).await;
    let gone = text(&made["ids"][0]);
    let from = cursor(&alan, &s.base).await;
    let mut events = alan
        .request(Method::GET, &format!("{}/events", s.base), None)
        .await;
    let mut stream = String::new();
    until(&mut events, &mut stream, "event: ready").await;

    // In a team Alan cannot see: an issue, a comment on it, and a relation to one he can.
    let hidden = s
        .ada
        .send(
            Method::POST,
            &issues,
            json!({ "team_id": other, "title": "Secret" }),
        )
        .await;
    let hidden_id = text(&hidden["id"]);
    let words = json!({ "lines": [{ "kind": "paragraph", "spans": [{ "text": "psst" }] }] });
    let comments = format!("{issues}/{hidden_id}/comments");
    let commented = s.ada.send(Method::POST, &comments, words.clone()).await;
    let hidden_comment = text(&commented["comments"][0]["id"]);
    let relation = json!({ "kind": "related", "other": seen["id"] });
    s.ada
        .send(
            Method::POST,
            &format!("{issues}/{hidden_id}/relations"),
            relation,
        )
        .await;
    // A comment he may hear of.
    let said = format!("{issues}/{}/comments", text(&seen["id"]));
    let heard = s.ada.send(Method::POST, &said, words).await;
    let heard_comment = text(&heard["comments"][0]["id"]);
    // A view she stops sharing leaves his sight.
    let share = json!({ "writes": [
        { "action": "update", "model": "view", "id": gone, "fields": { "shared": false } },
    ] });
    s.ada.send(Method::POST, &records, share).await;

    let changes = alan.get(&format!("{}/changes?since={from}", s.base)).await;
    assert_eq!(changes["resync"], false, "{changes}");
    assert!(ids(&changes["changed"]["comment"]).contains(&heard_comment));
    assert!(
        ids(&changes["removed"]["view"]).contains(&gone),
        "{changes}"
    );
    assert!(
        ids(&changes["issues"]).contains(&text(&seen["id"])),
        "{changes}"
    );
    until(&mut events, &mut stream, &heard_comment).await;
    until(&mut events, &mut stream, &gone).await;
    for secret in [&hidden_id, &hidden_comment, &other] {
        assert!(!changes.to_string().contains(secret.as_str()), "{changes}");
        assert!(!stream.contains(secret.as_str()), "{stream}");
    }

    // Ada, who sees it all, still has the view: to her it changed.
    let hers = s.ada.get(&format!("{}/changes?since={from}", s.base)).await;
    assert!(ids(&hers["changed"]["view"]).contains(&gone), "{hers}");
    assert!(ids(&hers["changed"]["issue"]).contains(&hidden_id));
}

#[sqlx::test(migrations = "../../migrations")]
async fn deletion_lost_access_and_a_compacted_log_are_told(pool: PgPool) {
    let srv = serve(pool.clone()).await;
    let (s, alan, _) = two_teams(&srv).await;
    let issue = s.issue("Doomed", 0).await;
    let id = text(&issue["id"]);
    let changes = |from: i64| format!("{}/changes?since={from}", s.base);

    let from = cursor(&alan, &s.base).await;
    let path = format!("{}/records", s.base);
    let delete = json!({ "writes": [{ "action": "delete", "model": "issue", "id": id }] });
    s.ada.send(Method::POST, &path, delete).await;
    let after = alan.get(&changes(from)).await;
    assert!(ids(&after["removed"]["issue"]).contains(&id), "{after}");

    // Taken out of the team: what he may read changed.
    let from = cursor(&alan, &s.base).await;
    let memberships = s
        .ada
        .get(&format!("{path}/membership?field=team_id&value={}", s.team))
        .await;
    let me = alan.get("/session").await["account"]["id"].clone();
    let his = memberships["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["user_id"] == me)
        .unwrap();
    let mut events = alan
        .request(Method::GET, &format!("{}/events", s.base), None)
        .await;
    let mut stream = String::new();
    until(&mut events, &mut stream, "event: ready").await;
    let leave =
        json!({ "writes": [{ "action": "delete", "model": "membership", "id": his["id"] }] });
    s.ada.send(Method::POST, &path, leave).await;
    assert_eq!(alan.get(&changes(from)).await["resync"], true);
    until(&mut events, &mut stream, "event: resync").await;

    // A point the log no longer reaches, or one it never had.
    let now = cursor(&s.ada, &s.base).await;
    assert_eq!(s.ada.get(&changes(now + 100)).await["resync"], true);
    assert_eq!(s.ada.get(&changes(now - 1)).await["resync"], false);
    sqlx::query("UPDATE workspace_sync_state SET min_retained_sync_id = $1")
        .bind(now)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(s.ada.get(&changes(now - 1)).await["resync"], true);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_read_holds_everything_written_before_it_on_either_process(pool: PgPool) {
    let one = serve(pool.clone()).await;
    let two = support::replica(pool, |c| c.dev_auth = true).await;
    let s = seeded(&one).await;
    let issue = text(&s.issue("0", 0).await["id"]);
    let path = format!("{}/issues/{issue}", s.base);
    let there = Browser {
        srv: &two,
        cookie: s.ada.cookie.clone(),
    };
    // The number in the title of the last write that was answered.
    let written = AtomicU32::new(0);
    const WRITES: u32 = 40;

    let write = async {
        for n in 1..=WRITES {
            let title = json!({ "title": n.to_string() });
            match n % 3 {
                0 => s.ada.send(Method::PATCH, &path, title).await,
                1 => there.send(Method::PATCH, &path, title).await,
                // The public API leaves both processes' copies behind.
                _ => {
                    let body = json!({ "workspace": s.workspace, "title": n.to_string() });
                    let (status, answer) = one
                        .call(
                            Method::PATCH,
                            &format!("/api/v1/issues/{issue}"),
                            Some(s.ada.token()),
                            Some(body),
                        )
                        .await;
                    assert_eq!(status, 200, "{answer}");
                    answer
                }
            };
            written.store(n, Ordering::SeqCst);
        }
    };
    let read = |who: usize| {
        let (browser, path, written) = (
            if who.is_multiple_of(2) {
                &s.ada
            } else {
                &there
            },
            &path,
            &written,
        );
        async move {
            let mut reads = 0;
            loop {
                let before = written.load(Ordering::SeqCst);
                let title = browser.get(path).await["issue"]["title"].clone();
                let seen: u32 = text(&title).parse().unwrap();
                assert!(
                    seen >= before,
                    "read {seen} after write {before} was answered"
                );
                reads += 1;
                if before == WRITES {
                    return reads;
                }
            }
        }
    };
    let (reads, ()) = tokio::join!(futures::future::join_all((0..12).map(read)), write);
    assert!(reads.iter().all(|n| *n > 1), "{reads:?}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn changes_say_which_fields_of_an_issue_were_written(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let kept = text(&s.issue("Kept", 0).await["id"]);
    let gone = text(&s.issue("Gone", 0).await["id"]);
    let from = cursor(&s.ada, &s.base).await;
    let changes = format!("{}/changes?since={from}", s.base);
    let path = format!("{}/issues/{kept}", s.base);
    s.ada
        .send(Method::PATCH, &path, json!({ "title": "Renamed" }))
        .await;
    let told = s.ada.get(&changes).await;
    assert_eq!(told["fields"][&kept], json!(["title"]), "{told}");
    println!("{told}");

    // A second change adds its fields; an issue that was made or removed has none to name.
    s.ada
        .send(Method::PATCH, &path, json!({ "priority": 1 }))
        .await;
    let made = text(&s.issue("New", 0).await["id"]);
    let delete = json!({ "writes": [{ "action": "delete", "model": "issue", "id": gone }] });
    s.ada
        .send(Method::POST, &format!("{}/records", s.base), delete)
        .await;
    let told = s.ada.get(&changes).await;
    assert_eq!(
        told["fields"][&kept],
        json!(["priority", "title"]),
        "{told}"
    );
    assert!(told["fields"][&made].is_null(), "{told}");
    assert!(told["fields"][&gone].is_null(), "{told}");
}
