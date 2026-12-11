//! The inbox, the live event stream and presence.
use super::*;

#[sqlx::test(migrations = "../../migrations")]
async fn an_assignment_reaches_the_inbox(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let (status, invited) = srv
        .call(
            Method::POST,
            &format!("/workspaces/{}/invitations", s.workspace),
            Some(s.ada.token()),
            Some(json!({ "email": "alan@web.test", "role": 1, "team_id": s.team })),
        )
        .await;
    assert_eq!(status, 200, "{invited}");
    let alan = sign_in(&srv, "alan@web.test").await;
    let (status, joined) = srv
        .call(
            Method::POST,
            "/invitations/accept",
            Some(alan.token()),
            Some(json!({ "token": invited["token"] })),
        )
        .await;
    assert_eq!(status, 200, "{joined}");
    let his = alan.get(&format!("{}/directory", s.base)).await["me"]["user_id"].clone();
    let made = s.issue("For Alan", 0).await;
    s.ada
        .send(
            Method::PATCH,
            &format!("{}/issues/{}", s.base, text(&made["id"])),
            json!({ "assignee_id": his }),
        )
        .await;

    let inbox = alan.get(&format!("{}/inbox", s.base)).await;
    assert_eq!(inbox["unread"], 1);
    let item = &inbox["items"][0];
    assert_eq!(item["title"], "For Alan");
    let one = format!("{}/inbox/{}", s.base, text(&item["id"]));
    // Someone else's notification is not there to be changed.
    let (status, _) = s
        .ada
        .call(Method::PUT, &one, Some(json!({ "read": true })))
        .await;
    assert_eq!(status, 404);
    assert_eq!(item["from_agent"], false);
    // Snoozed, it leaves until asked for.
    let later = json!({ "until": item["created_at"].as_i64().unwrap() + 86_400_000 });
    let snoozed = alan
        .send(Method::PUT, &format!("{one}/snooze"), later)
        .await;
    assert_eq!(
        (&snoozed["items"], &snoozed["snoozed"], &snoozed["unread"]),
        (&json!([]), &json!(1), &json!(0))
    );
    let all = alan.get(&format!("{}/inbox?snoozed=true", s.base)).await;
    assert!(all["items"][0]["snoozed_until"].is_i64());
    // An app that shows the snoozed keeps hearing of them after a change.
    let kept = alan
        .send(
            Method::PUT,
            &format!("{one}?snoozed=true"),
            json!({ "read": false }),
        )
        .await;
    assert_eq!(kept["items"].as_array().unwrap().len(), 1);
    alan.send(Method::PUT, &format!("{one}/snooze"), json!({}))
        .await;
    // Reading all up to a point leaves what arrived after it.
    let at = item["created_at"].as_i64().unwrap();
    let through = |at: i64| format!("{}/inbox/read-all?through={at}", s.base);
    let (_, earlier) = alan.call(Method::POST, &through(at - 1), None).await;
    assert_eq!(earlier["unread"], 1);
    let (_, since) = alan.call(Method::POST, &through(at), None).await;
    assert_eq!(since["unread"], 0);
    // His issue, so its changes are his activity, and he follows it.
    let activity = alan.get(&format!("{}/activity", s.base)).await;
    assert_eq!(activity[0]["change"]["field"], "assignee_id");
    let followed = alan
        .get(&format!("{}/issues?subscribed=true", s.base))
        .await;
    assert_eq!(followed["total"], 1);
    let read = alan.send(Method::PUT, &one, json!({ "read": true })).await;
    assert_eq!(read["unread"], 0);
    let (status, emptied) = alan.call(Method::DELETE, &one, None).await;
    assert_eq!(status, 200, "{emptied}");
    assert_eq!(emptied["items"], json!([]));
    // Deleted by mistake, it comes back as a row written again.
    let back = json!({ "writes": [{
        "action": "put",
        "model": "notification_state",
        "fields": {
            "notification_id": item["id"], "user_id": his, "archived_at": null,
        },
    }] });
    alan.send(Method::POST, &format!("{}/records", s.base), back)
        .await;
    let restored = alan.get(&format!("{}/inbox", s.base)).await;
    assert_eq!(restored["items"][0]["id"], item["id"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_event_stream_names_what_changed_and_ends_with_the_session(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let mut events = s
        .ada
        .request(Method::GET, &format!("{}/events", s.base), None)
        .await;
    assert_eq!(events.status(), 200);
    assert_eq!(events.headers()[header::CONTENT_TYPE], "text/event-stream");
    let mut seen = String::new();
    until(&mut events, &mut seen, "event: ready").await;
    s.issue("Live", 0).await;
    until(&mut events, &mut seen, "event: change").await;
    until(&mut events, &mut seen, "\"issue\"").await;

    s.ada.call(Method::POST, "/auth/sign-out", None).await;
    let ended = tokio::time::timeout(Duration::from_secs(10), async {
        while events.chunk().await.unwrap().is_some() {}
    });
    ended.await.expect("the stream ends");
}

#[sqlx::test(migrations = "../../migrations")]
async fn presence_reaches_the_others_and_not_oneself(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let (_, invited) = srv
        .call(
            Method::POST,
            &format!("/workspaces/{}/invitations", s.workspace),
            Some(s.ada.token()),
            Some(json!({ "email": "alan@web.test", "role": 1, "team_id": s.team })),
        )
        .await;
    let alan = sign_in(&srv, "alan@web.test").await;
    let (status, joined) = srv
        .call(
            Method::POST,
            "/invitations/accept",
            Some(alan.token()),
            Some(json!({ "token": invited["token"] })),
        )
        .await;
    assert_eq!(status, 200, "{joined}");
    let issue = s.issue("Looked at", 0).await;
    let events = format!("{}/events", s.base);
    let mut hers = s.ada.request(Method::GET, &events, None).await;
    let mut his = alan.request(Method::GET, &events, None).await;
    let (mut ada_saw, mut alan_saw) = (String::new(), String::new());
    until(&mut hers, &mut ada_saw, "event: ready").await;
    until(&mut his, &mut alan_saw, "event: ready").await;

    let say = format!("{}/presence", s.base);
    let here = json!({ "issue_id": issue["id"], "typing": true });
    let (status, _) = alan.call(Method::POST, &say, Some(here)).await;
    assert_eq!(status, 204);
    until(&mut hers, &mut ada_saw, "event: presence").await;
    until(&mut hers, &mut ada_saw, "\"typing\":true").await;
    // His own is not told to him: the next thing he hears is a change.
    s.issue("After", 0).await;
    until(&mut his, &mut alan_saw, "event: change").await;
    assert!(!alan_saw.contains("event: presence"), "{alan_saw}");

    let unknown = json!({ "issue_id": uuid::Uuid::now_v7() });
    let (status, _) = alan.call(Method::POST, &say, Some(unknown)).await;
    assert_eq!(status, 404);

    // Taken out of the workspace, he is no longer heard.
    let records = format!("{}/records", s.base);
    let me = text(&alan.get("/session").await["account"]["id"]);
    let memberships = s
        .ada
        .get(&format!("{records}/membership?field=user_id&value={me}"))
        .await;
    let writes: Vec<J> = memberships["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| json!({ "action": "delete", "model": "membership", "id": m["id"] }))
        .collect();
    s.ada
        .send(Method::POST, &records, json!({ "writes": writes }))
        .await;
    let here = json!({ "issue_id": issue["id"] });
    let (status, _) = alan.call(Method::POST, &say, Some(here)).await;
    assert_eq!(status, 403);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_stream_resumes_with_only_what_was_missed(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let before = s.issue("Before", 0).await;
    let events = format!("{}/events", s.base);
    let from = cursor(&s.ada, &s.base).await;

    let missed = s.issue("While away", 0).await;
    let mut resumed = s
        .ada
        .srv
        .http
        .get(format!("{}/api/web{events}", srv.base))
        .header(header::COOKIE, &s.ada.cookie)
        .header("last-event-id", from.to_string())
        .send()
        .await
        .unwrap();
    let mut seen = String::new();
    until(&mut resumed, &mut seen, "\"resumed\":true").await;
    let told = seen.find("event: change").expect("the change comes first");
    assert!(told < seen.find("event: ready").unwrap(), "{seen}");
    assert!(seen.contains(&text(&missed["id"])), "{seen}");
    assert!(!seen.contains(&text(&before["id"])), "{seen}");

    // Nothing missed: nothing but `ready`.
    let now = cursor(&s.ada, &s.base).await;
    let quiet = s.ada.get(&format!("{}/changes?since={now}", s.base)).await;
    assert_eq!(quiet["models"], json!([]));
    assert_eq!(quiet["cursor"], now);

    // A sub-issue shows on its parent's page.
    let part = json!({ "team_id": s.team, "title": "Part", "parent_id": before["id"] });
    s.ada
        .send(Method::POST, &format!("{}/issues", s.base), part)
        .await;
    let told = s.ada.get(&format!("{}/changes?since={now}", s.base)).await;
    assert!(
        ids(&told["issues"]).contains(&text(&before["id"])),
        "{told}"
    );
    // Taken out again, any page may have shown it.
    let child = ids(&told["changed"]["issue"]);
    let from = told["cursor"].as_i64().unwrap();
    let freed = json!({ "writes": [
        { "action": "update", "model": "issue", "id": child[0], "fields": { "parent_id": null } },
    ] });
    s.ada
        .send(Method::POST, &format!("{}/records", s.base), freed)
        .await;
    let told = s.ada.get(&format!("{}/changes?since={from}", s.base)).await;
    assert!(told.get("issues").is_none(), "{told}");

    // A write answers with the point it reached.
    let write = s
        .ada
        .request(
            Method::POST,
            &format!("{}/issues", s.base),
            Some(json!({ "team_id": s.team, "title": "Written" })),
        )
        .await;
    let reached: i64 = write.headers()["x-tracklet-cursor"]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!(reached > now);
}
