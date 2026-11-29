//! Scenes `detail-*` (HBR-5): file and PNG attachments, activity events and the inbox rows.
//!
//! Owns: `studio_detail`, called by `studio_list::studio`.
use super::builders::*;
use model::Entity as _;
use model::*;
use uuid::Uuid;

/// Add the HBR-5 satellites (attachments, history, comments) and six notifications.
pub(super) fn studio_detail(rows: &mut Vec<Row>, k: &Ids, by_num: &[i64]) {
    use ModelKind as M;
    let iid = studio_iid;
    let mut push = |model: ModelKind, rid: Uuid, f: Fields| {
        let mut r = Row::new(model, rid, f);
        r.groups = vec![if model == M::Notification {
            k.me
        } else {
            k.eng
        }];
        rows.push(r);
    };
    // Attachment (the file card on HBR-5).
    push(
        M::Attachment,
        id(2500),
        Attachment {
            id: id(2500),
            team_id: k.eng,
            issue_id: iid(5),
            filename: "floor-plan-v2.pdf".into(),
            size: 52_756,
            content_type: "application/pdf".into(),
            s3_key: "fixtures/floor-plan-v2.pdf".into(),
            creator_id: k.me,
            created_at: FIXED_NOW_MS - 20 * 3_600_000,
        }
        .to_fields(),
    );
    // Activity events on HBR-5: project added, self-assigned, label added / removed.
    let events: [(&str, Option<String>, Option<String>, i64); 5] = [
        // Collapsed "resolved the thread" block (no thread model: an IssueHistory marker).
        ("thread_resolved", None, Some("1".into()), 19 * 3_600_000),
        (
            "project_id",
            None,
            Some(k.projects[2].to_string()),
            2 * 3_600_000,
        ),
        ("assignee_id", None, Some(k.me.to_string()), 180_000),
        ("label_ids", None, Some("Bug".into()), 180_000),
        ("label_ids", Some("Improvement".into()), None, 170_000),
    ];
    for (i, (field, from, to, ago)) in events.into_iter().enumerate() {
        let hid = id(2600 + i as u128);
        push(
            M::IssueHistory,
            hid,
            IssueHistory {
                id: hid,
                team_id: k.eng,
                issue_id: iid(5),
                actor_id: k.me,
                field: field.into(),
                from_value: from,
                to_value: to,
                created_at: FIXED_NOW_MS - ago,
            }
            .to_fields(),
        );
    }
    // Comments: none on HBR-5 (a collapsed resolved thread stands in, see `thread_resolved` above).
    for (i, (who, text, ago)) in Vec::<(usize, &str, i64)>::new().into_iter().enumerate() {
        let cid = id(2000 + i as u128);
        push(
            M::Comment,
            cid,
            Comment {
                id: cid,
                team_id: k.eng,
                issue_id: iid(5),
                author_id: k.users[who],
                body: LoroBytes(richtext::from_plain(text)),
                parent_id: None,
                created_at: FIXED_NOW_MS - ago,
            }
            .to_fields(),
        );
    }
    // Inbox: six notifications over the first six rows of the table.
    for i in 0..6 {
        let nid = id(3000 + i as u128);
        push(
            M::Notification,
            nid,
            Notification {
                id: nid,
                user_id: k.me,
                kind: (i % 3) as i64,
                issue_id: Some(iid(by_num[i])),
                actor_id: k.users[1 + i % 5],
                read_at: if i > 3 { Some(FIXED_NOW_MS) } else { None },
                created_at: FIXED_NOW_MS - (i as i64 + 1) * 3_000_000,
            }
            .to_fields(),
        );
    }
}
