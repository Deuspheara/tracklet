//! Issues: listing and paging, writing, comments, relations, moving, sub-issues, repeats and repeated writes.
use super::*;

#[sqlx::test(migrations = "../../migrations")]
async fn lists_group_filter_and_page(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let progress = s.state("In Progress").await;
    let backlog = s.state("Backlog").await;
    let low = s.issue("Low one", 4).await;
    s.issue("Urgent one", 1).await;
    let moved = s.issue("Moved one", 0).await;
    let later = s.issue("Later one", 2).await;
    for (issue, state) in [(&moved, &progress), (&later, &backlog)] {
        s.ada
            .send(
                Method::PATCH,
                &format!("{}/issues/{}", s.base, text(&issue["id"])),
                json!({ "state_id": state }),
            )
            .await;
    }

    let titles = |page: &J| -> Vec<String> {
        page["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| text(&i["title"]))
            .collect()
    };
    let all = s.ada.get(&format!("{}/issues", s.base)).await;
    // Started, then todo by priority, then backlog.
    assert_eq!(
        titles(&all),
        ["Moved one", "Urgent one", "Low one", "Later one"]
    );
    assert_eq!(all["total"], 4);
    let groups: Vec<(String, i64)> = all["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| (text(&g["name"]), g["count"].as_i64().unwrap()))
        .collect();
    assert_eq!(
        groups,
        [
            ("In Progress".into(), 1),
            ("Todo".into(), 2),
            ("Backlog".into(), 1)
        ]
    );

    let first = s.ada.get(&format!("{}/issues?limit=3", s.base)).await;
    let cursor = text(&first["next_cursor"]);
    let second = s
        .ada
        .get(&format!("{}/issues?limit=3&cursor={cursor}", s.base))
        .await;
    assert_eq!(titles(&second), ["Later one"]);
    assert!(second["next_cursor"].is_null());

    let active = s.ada.get(&format!("{}/issues?scope=active", s.base)).await;
    assert_eq!(active["total"], 3);
    // The query parameters carry the JSON saved views store.
    let list = |query: &[(&str, J)]| {
        let mut url = url::form_urlencoded::Serializer::new(String::new());
        for (name, value) in query {
            url.append_pair(name, &value.to_string());
        }
        format!("{}/issues?{}", s.base, url.finish())
    };
    let urgent_only = json!({ "clauses": [{ "f": "priority", "o": "is", "v": [1] }] });
    let urgent = s.ada.get(&list(&[("filter", urgent_only)])).await;
    assert_eq!(titles(&urgent), ["Urgent one"]);

    let by_priority =
        json!({ "grouping": "Priority", "ordering": "Title", "sub_grouping": "Status" });
    let grouped = s.ada.get(&list(&[("display", by_priority)])).await;
    assert_eq!(
        titles(&grouped),
        ["Urgent one", "Later one", "Low one", "Moved one"]
    );
    let keys: Vec<String> = grouped["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| text(&g["key"]))
        .collect();
    assert_eq!(
        keys,
        ["priority:1", "priority:2", "priority:4", "priority:0"]
    );
    assert_eq!(grouped["groups"][0]["parts"][0]["name"], "Todo");

    // Sub-issues follow their parent when the list is nested.
    s.ada
        .send(
            Method::PATCH,
            &format!("{}/issues/{}", s.base, text(&low["id"])),
            json!({ "parent_id": later["id"] }),
        )
        .await;
    let nested = json!({ "grouping": "None", "ordering": "Title", "nested": true });
    let family = s.ada.get(&list(&[("display", nested)])).await;
    assert_eq!(
        titles(&family),
        ["Later one", "Low one", "Moved one", "Urgent one"]
    );
    let paged = json!({ "grouping": "None", "ordering": "Priority", "nested": true });
    let first_two = format!("{}&limit=2", list(&[("display", paged.clone())]));
    let first_two = s.ada.get(&first_two).await;
    let rest = format!(
        "{}&cursor={}",
        list(&[("display", paged)]),
        text(&first_two["next_cursor"])
    );
    let rest = s.ada.get(&rest).await;
    assert_eq!(titles(&first_two), ["Urgent one", "Later one"]);
    assert_eq!(titles(&rest), ["Low one", "Moved one"]);
    let (status, _) = s
        .ada
        .call(Method::GET, &format!("{}/issues?filter=no", s.base), None)
        .await;
    assert_eq!(status, 400);
    let found = s.ada.get(&format!("{}/issues?q=low", s.base)).await;
    assert_eq!(titles(&found), ["Low one"]);
    let by_key = format!("{}/issues/{}", s.base, text(&low["identifier"]));
    assert_eq!(s.ada.get(&by_key).await["issue"]["title"], "Low one");
    let (status, _) = s
        .ada
        .call(
            Method::GET,
            &format!("{}/issues?cursor=nonsense", s.base),
            None,
        )
        .await;
    assert_eq!(status, 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_description_changed_meanwhile_is_not_overwritten(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let made = s.issue("Write it", 0).await;
    let path = format!("{}/issues/{}", s.base, text(&made["id"]));
    let user = s.ada.get(&format!("{}/directory", s.base)).await["me"]["user_id"].clone();
    let opened = s.ada.get(&path).await["description"].clone();
    assert_eq!(opened["lines"], json!([]));

    let lines = json!([
        { "kind": "heading1", "spans": [{ "text": "Plan" }] },
        { "kind": "paragraph", "spans": [
            { "text": "Ask " },
            { "text": "@ada", "mention": format!("u:{}", text(&user)) },
        ] },
    ]);
    let stale = json!([{ "kind": "paragraph", "spans": [{ "text": "stale edit" }] }]);
    let save = |lines: &J, base: &J| json!({ "lines": lines, "base_version": base });
    let saved = s
        .ada
        .send(
            Method::PUT,
            &format!("{path}/description"),
            save(&lines, &opened["version"]),
        )
        .await;
    assert_eq!(saved["lines"], lines);

    let (status, conflict) = s
        .ada
        .call(
            Method::PUT,
            &format!("{path}/description"),
            Some(save(&stale, &opened["version"])),
        )
        .await;
    assert_eq!(status, 409, "{conflict}");
    assert_eq!(conflict["current"], saved);
    assert_eq!(s.ada.get(&path).await["description"], saved);
}

#[sqlx::test(migrations = "../../migrations")]
async fn comments_reactions_and_deleting(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let made = s.issue("Talk", 0).await;
    let path = format!("{}/issues/{}", s.base, text(&made["id"]));

    let commented = s
        .ada
        .send(Method::POST, &format!("{path}/comments"), json!({ "lines": [{ "kind": "paragraph", "spans": [{ "text": "Seen", "bold": true }] }] }))
        .await;
    let comment = commented["comments"][0].clone();
    assert_eq!(
        comment["lines"][0]["spans"][0],
        json!({ "text": "Seen", "bold": true })
    );
    let react = json!({ "emoji": "👍", "comment_id": comment["id"] });
    let reacted = s
        .ada
        .send(Method::POST, &format!("{path}/reactions"), react.clone())
        .await;
    assert_eq!(
        reacted["comments"][0]["reactions"],
        json!([{ "emoji": "👍", "count": 1, "mine": true }])
    );
    let taken_back = s
        .ada
        .send(Method::POST, &format!("{path}/reactions"), react)
        .await;
    assert_eq!(taken_back["comments"][0]["reactions"], json!([]));
    let rewritten = json!({ "lines": [{ "kind": "paragraph", "spans": [{ "text": "Noted" }] }] });
    let edited = s
        .ada
        .send(
            Method::PUT,
            &format!("{path}/comments/{}", text(&comment["id"])),
            rewritten,
        )
        .await;
    assert_eq!(
        edited["comments"][0]["lines"][0]["spans"][0]["text"],
        "Noted"
    );
    let (status, gone) = s
        .ada
        .call(
            Method::DELETE,
            &format!("{path}/comments/{}", text(&comment["id"])),
            None,
        )
        .await;
    assert_eq!(status, 200, "{gone}");
    assert_eq!(gone["comments"], json!([]));

    let (status, deleted) = s.ada.call(Method::DELETE, &path, None).await;
    assert_eq!(status, 200, "{deleted}");
    assert_eq!(deleted["deleted"], true);
    assert_eq!(s.ada.get(&format!("{}/issues", s.base)).await["total"], 0);
    let (status, back) = s
        .ada
        .call(Method::POST, &format!("{path}/restore"), None)
        .await;
    assert_eq!(status, 200, "{back}");
    assert_eq!(back["deleted"], false);
    assert_eq!(s.ada.get(&format!("{}/issues", s.base)).await["total"], 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn issues_are_related_nested_and_copied(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let (one, two) = (s.issue("First", 2).await, s.issue("Second", 0).await);
    let path = |issue: &J| format!("{}/issues/{}", s.base, text(&issue["id"]));
    let relate = |kind: &str, other: &J| json!({ "kind": kind, "other": other["identifier"] });

    let detail = s
        .ada
        .send(
            Method::POST,
            &format!("{}/relations", path(&one)),
            relate("blocked_by", &two),
        )
        .await;
    assert_eq!(detail["relations"][0]["kind"], "blocked_by");
    let other_side = s.ada.get(&path(&two)).await;
    assert_eq!(other_side["relations"][0]["kind"], "blocks");

    // One relation per pair, and none with itself.
    for body in [relate("related", &two), relate("related", &one)] {
        let (status, answer) = s
            .ada
            .call(
                Method::POST,
                &format!("{}/relations", path(&one)),
                Some(body),
            )
            .await;
        assert_eq!(status, 400, "{answer}");
    }
    let relation = text(&detail["relations"][0]["id"]);
    let detail = s
        .ada
        .call(
            Method::DELETE,
            &format!("{}/relations/{relation}", path(&one)),
            None,
        )
        .await
        .1;
    assert_eq!(detail["relations"], json!([]));

    // A duplicate is closed.
    let detail = s
        .ada
        .send(
            Method::POST,
            &format!("{}/relations", path(&two)),
            relate("duplicate_of", &one),
        )
        .await;
    let closed = detail["issue"]["state_id"].clone();
    assert_ne!(closed, two["state_id"]);

    // A parent cannot become its own descendant.
    let child = s
        .ada
        .send(
            Method::PATCH,
            &path(&two),
            json!({ "parent_id": one["id"] }),
        )
        .await;
    assert_eq!(child["parent_id"], one["id"]);
    for parent in [&two["id"], &one["id"]] {
        let (status, answer) = s
            .ada
            .call(
                Method::PATCH,
                &path(&one),
                Some(json!({ "parent_id": parent })),
            )
            .await;
        assert_eq!(status, 400, "{answer}");
    }

    let copy = s
        .ada
        .send(
            Method::POST,
            &format!("{}/duplicate", path(&one)),
            json!({}),
        )
        .await;
    assert_eq!(copy["title"], "Copy of First");
    assert_eq!(copy["priority"], 2);
    assert_ne!(copy["number"], one["number"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_issue_moves_to_another_team_with_what_hangs_off_it(pool: PgPool) {
    let srv = serve(pool).await;
    let (s, alan, design) = two_teams(&srv).await;
    let (one, two) = (s.issue("Moving", 2).await, s.issue("Stays", 0).await);
    let path = |issue: &J| format!("{}/issues/{}", s.base, text(&issue["id"]));
    let child = s
        .ada
        .send(
            Method::POST,
            &format!("{}/issues", s.base),
            json!({ "team_id": s.team, "title": "Part", "parent_id": one["id"] }),
        )
        .await;
    s.ada
        .send(
            Method::POST,
            &format!("{}/comments", path(&one)),
            json!({ "lines": [{ "kind": "paragraph", "spans": [{ "text": "Kept" }] }] }),
        )
        .await;
    s.ada
        .send(
            Method::POST,
            &format!("{}/relations", path(&one)),
            json!({ "kind": "blocked_by", "other": two["identifier"] }),
        )
        .await;
    let to = |team: &str| Some(json!({ "team_id": team }));
    let moving = format!("{}/move", path(&one));

    // Not into a team one cannot read, nor into the one it is in.
    let (status, answer) = alan.call(Method::POST, &moving, to(&design)).await;
    assert_eq!(status, 404, "{answer}");
    let (status, answer) = s.ada.call(Method::POST, &moving, to(&s.team)).await;
    assert_eq!(status, 400, "{answer}");

    let moved = s
        .ada
        .send(Method::POST, &moving, json!({ "team_id": design }))
        .await;
    assert_eq!(moved["team_id"], json!(design));
    assert!(text(&moved["identifier"]).starts_with("DES-"), "{moved}");
    assert_eq!(moved["title"], "Moving");
    assert_eq!(moved["priority"], 2);
    let detail = s.ada.get(&path(&moved)).await;
    assert_eq!(
        detail["comments"][0]["lines"][0]["spans"][0]["text"],
        "Kept"
    );
    assert_eq!(detail["children"][0]["id"], child["id"]);
    assert_eq!(detail["relations"][0]["kind"], "blocked_by");
    let other_side = s.ada.get(&path(&two)).await;
    assert_eq!(other_side["relations"][0]["kind"], "blocks");
    let (status, answer) = s.ada.call(Method::GET, &path(&one), None).await;
    assert_eq!(status, 404, "{answer}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_issue_is_filed_with_sub_issues_and_a_schedule(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let lines = s
        .ada
        .send(
            Method::POST,
            "/text/lines",
            json!({ "markdown": "## Steps\n- one" }),
        )
        .await;
    assert_eq!(lines["lines"][0]["kind"], "heading2");
    let back = s
        .ada
        .send(Method::POST, "/text/markdown", lines.clone())
        .await;
    assert!(text(&back["markdown"]).contains("## Steps"));
    let chart = s
        .ada
        .send(
            Method::POST,
            "/text/diagram",
            json!({ "source": "graph LR\nA[Start] --> B{Ready?}" }),
        )
        .await;
    assert_eq!(chart["boxes"][1]["shape"], "choice");
    assert_eq!(chart["lines"][0]["arrow"], true);
    let (status, _) = s
        .ada
        .call(
            Method::POST,
            "/text/diagram",
            Some(json!({ "source": "graph TD\n--> nowhere" })),
        )
        .await;
    assert_eq!(status, 400);

    let made = s
        .ada
        .send(
            Method::POST,
            &format!("{}/issues", s.base),
            json!({ "team_id": s.team, "title": "Weekly", "description": lines["lines"],
                    "estimate": 3, "sub_issues": ["First", "  ", "Second"],
                    "repeat": { "unit": 1, "every": 1 } }),
        )
        .await;
    assert_eq!(made["sub_issues"], json!({ "total": 2, "done": 0 }));
    assert!(made["due_on"].is_i64());
    let series = s
        .ada
        .get(&format!("{}/records/recurring_issue", s.base))
        .await;
    let rule = &series["rows"][0];
    assert_eq!(
        (&rule["title"], &rule["last_due"]),
        (&json!("Weekly"), &made["due_on"])
    );
    assert!(text(&rule["description"]).contains("## Steps"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_issue_is_handed_to_an_agent_and_only_to_an_agent(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let agent = s
        .ada
        .send(
            Method::POST,
            &format!("/core/workspaces/{}/agents", s.workspace),
            json!({ "name": "Scout" }),
        )
        .await;
    let ws = &s.workspace;
    let directory = s.ada.get(&format!("/workspaces/{ws}/directory")).await;
    let human = directory["users"]
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["is_agent"] == false)
        .unwrap();
    let made = s
        .ada
        .send(
            Method::POST,
            &format!("/workspaces/{ws}/issues"),
            json!({ "team_id": s.team, "title": "For the agent",
                "delegate_agent_id": agent["agent_id"] }),
        )
        .await;
    assert_eq!(made["delegate_agent_id"], agent["agent_id"]);
    let path = format!("/workspaces/{ws}/issues/{}", text(&made["id"]));
    let cleared = s
        .ada
        .send(Method::PATCH, &path, json!({ "delegate_agent_id": null }))
        .await;
    assert_eq!(cleared["delegate_agent_id"], J::Null);
    let (status, _) = s
        .ada
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "delegate_agent_id": human["id"] })),
        )
        .await;
    assert_eq!(status, 422);
}

#[sqlx::test(migrations = "../../migrations")]
async fn sub_issues_are_put_in_order_by_hand(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let parent = s.issue("Whole", 0).await;
    let mut parts = vec![];
    for title in ["one", "two", "three"] {
        let part = s
            .ada
            .send(
                Method::POST,
                &format!("{}/issues", s.base),
                json!({ "team_id": s.team, "title": title, "parent_id": parent["id"] }),
            )
            .await;
        parts.push(text(&part["id"]));
    }
    let place = |id: &str| format!("{}/issues/{id}/position", s.base);
    let order = |detail: &J| -> Vec<String> {
        let children = detail["children"].as_array().unwrap();
        children.iter().map(|c| text(&c["title"])).collect()
    };
    let moved = s
        .ada
        .send(
            Method::PUT,
            &place(&parts[2]),
            json!({ "before": parts[1] }),
        )
        .await;
    assert_eq!(order(&moved), ["one", "three", "two"]);
    let moved = s.ada.send(Method::PUT, &place(&parts[0]), json!({})).await;
    assert_eq!(order(&moved), ["three", "two", "one"]);
    let (status, _) = s
        .ada
        .call(Method::PUT, &place(&text(&parent["id"])), Some(json!({})))
        .await;
    assert_eq!(status, 400);

    // A card dropped in a column is ordered among those shown with it.
    let rank = format!("{}/issues/{}/rank", s.base, parts[1]);
    let (status, _) = s
        .ada
        .call(
            Method::PUT,
            &rank,
            Some(json!({ "others": [parts[2], parts[0]], "index": 1 })),
        )
        .await;
    assert_eq!(status, 204);
    let detail = s
        .ada
        .get(&format!("{}/issues/{}", s.base, text(&parent["id"])))
        .await;
    assert_eq!(order(&detail), ["three", "two", "one"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_issue_that_exists_is_made_to_repeat(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let issue = s.issue("Water the plants", 2).await;
    let path = format!("{}/issues/{}/repeat", s.base, text(&issue["id"]));
    let today = today(); // Weekly, the next one is a week on.
    let detail = s
        .ada
        .send(
            Method::POST,
            &path,
            json!({ "unit": 1, "every": 1, "today": today }),
        )
        .await;
    assert_eq!(detail["issue"]["due_on"], today + 7);
    let series = s
        .ada
        .get(&format!("{}/records/recurring_issue", s.base))
        .await;
    let row = &series["rows"][0];
    assert_eq!(
        (&row["title"], &row["priority"], &row["last_due"]),
        (&json!("Water the plants"), &json!(2), &json!(today + 7))
    );
    let (status, _) = s
        .ada
        .call(
            Method::POST,
            &path,
            Some(json!({ "unit": 9, "every": 1, "today": today })),
        )
        .await;
    assert_eq!(status, 422);
}

/// An app that gets no answer sends the same request again: nothing happens twice.
#[sqlx::test(migrations = "../../migrations")]
async fn a_repeated_write_happens_once(pool: PgPool) {
    let srv = serve(pool).await;
    let s = seeded(&srv).await;
    let twice = async |method: Method, path: String, key: &str, body: J| {
        let mut answers = vec![];
        for _ in 0..2 {
            let r = s
                .ada
                .keyed(method.clone(), &path, key, Some(body.clone()))
                .await;
            assert_eq!(r.status(), 200, "{method} {path}");
            answers.push(r.json::<J>().await.unwrap());
        }
        answers
    };
    let key = |n: u8| format!("0b6e0a52-3f4e-4c1a-9d2b-1f6a7c8d9e0{n}");
    let issues = format!("{}/issues", s.base);

    // With the key alone, and with an id of the app's own.
    let made = twice(
        Method::POST,
        issues.clone(),
        &key(1),
        json!({ "team_id": s.team, "title": "Once", "sub_issues": ["part"] }),
    )
    .await;
    assert_eq!(made[0]["id"], made[1]["id"]);
    let chosen = "5f0c4a1e-8d2b-4b7a-9c3e-2a6f1d8b4c70";
    let own = twice(
        Method::POST,
        issues.clone(),
        &key(2),
        json!({ "id": chosen, "team_id": s.team, "title": "Mine" }),
    )
    .await;
    assert_eq!(
        (text(&own[0]["id"]), text(&own[1]["id"])),
        (chosen.into(), chosen.into())
    );
    // The same id again under another key, as after the keys were forgotten.
    let late = twice(
        Method::POST,
        issues.clone(),
        &key(3),
        json!({ "id": chosen, "team_id": s.team, "title": "Mine" }),
    )
    .await;
    assert_eq!(late[0]["identifier"], own[0]["identifier"]);
    let listed = s.ada.get(&issues).await;
    assert_eq!(listed["total"], 3, "{listed}");

    let issue = format!("{issues}/{chosen}");
    let comment = json!({ "lines": [{ "kind": "paragraph", "spans": [{ "text": "Hi" }] }] });
    let said = twice(Method::POST, format!("{issue}/comments"), &key(4), comment).await;
    assert_eq!(said[1]["comments"].as_array().unwrap().len(), 1);
    // A reaction is toggled: a repeat must not take it back.
    let reacted = twice(
        Method::POST,
        format!("{issue}/reactions"),
        &key(5),
        json!({ "emoji": "👍" }),
    )
    .await;
    assert_eq!(reacted[1]["reactions"][0]["count"], 1, "{}", reacted[1]);

    let changed = twice(
        Method::PATCH,
        issue.clone(),
        &key(6),
        json!({ "priority": 1 }),
    )
    .await;
    assert_eq!(changed[1]["priority"], 1);
    let activity = s.ada.get(&issue).await["activity"].clone();
    let priorities = activity
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["field"] == "priority")
        .count();
    assert_eq!(priorities, 1, "{activity}");

    // No key: each request is a change of its own.
    s.issue("Twice", 0).await;
    s.issue("Twice", 0).await;
    assert_eq!(s.ada.get(&issues).await["total"], 5);
    let refused = s
        .ada
        .keyed(
            Method::PATCH,
            &issue,
            "again",
            Some(json!({ "priority": 2 })),
        )
        .await;
    assert_eq!(refused.status(), 400);
}
