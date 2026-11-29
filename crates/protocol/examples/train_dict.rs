//! Train the shared zstd dictionary from synthetic traffic shaped like the seed workspace:
//!   cargo run --release -p protocol --example train_dict
//! Writes crates/protocol/dict/tracklet.dict (embedded into every client and server build; bump
//! the file and PROTOCOL_VERSION together if the traffic shape changes a lot).
use model::*;
use protocol::*;
use uuid::Uuid;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n.wrapping_mul(0x9E3779B97F4A7C15F39CC0605CEDC835) | (7u128 << 76))
}

pub fn samples() -> Vec<ServerMsg> {
    let (team, ws) = (id(1), id(2));
    let mut out = vec![];
    let titles = [
        "Fix login redirect",
        "Add dark mode",
        "Improve search index",
        "Refactor board drag and drop",
        "Document webhook retries",
        "Optimize sync latency",
        "Support export to CSV",
    ];
    for i in 0..2500u128 {
        let mut a: Vec<SyncAction> = vec![];
        let issue = id(1000 + i);
        let n = (i % 7) as usize;
        let (action, data) = match i % 5 {
            0 => {
                let mut f = Issue {
                    id: issue,
                    team_id: team,
                    number: i as i64,
                    title: titles[n].into(),
                    description: LoroBytes::default(),
                    state_id: id(100 + i % 5),
                    priority: (i % 5) as i64,
                    assignee_id: Some(id(i % 25)),
                    delegate_agent_id: None,
                    label_ids: vec![id(i % 10)],
                    estimate: None,
                    due_date: None,
                    parent_id: None,
                    project_id: None,
                    cycle_id: None,
                    sort_key: format!("{:08x}", i * 7919),
                    creator_id: id(3),
                    created_at: 1_700_000_000_000 + i as i64,
                    archived_at: None,
                }
                .to_fields();
                f.insert("id".into(), Value::Id(issue));
                (Action::Insert, f)
            }
            1 => (
                Action::Update,
                Fields::from([("state_id".to_string(), Value::Id(id(100 + i % 5)))]),
            ),
            2 => (
                Action::Update,
                Fields::from([("priority".to_string(), Value::Int((i % 5) as i64))]),
            ),
            3 => (
                Action::Update,
                Fields::from([("title".to_string(), Value::Str(titles[n].into()))]),
            ),
            _ => (
                Action::Update,
                Fields::from([("assignee_id".to_string(), Value::Id(id(i % 25)))]),
            ),
        };
        a.push(SyncAction {
            sync_id: 1000 + i as i64,
            model: ModelKind::Issue,
            model_id: issue,
            action,
            data,
            groups: vec![team],
            row_groups: vec![],
            tx_id: id(5000 + i),
            actor_id: id(i % 25),
            ts: 1_700_000_000_000 + i as i64 * 13,
        });
        if i % 5 == 1 {
            let mut h = Fields::new();
            h.insert("id".into(), Value::Id(id(9000 + i)));
            h.insert("team_id".into(), Value::Id(team));
            h.insert("issue_id".into(), Value::Id(issue));
            h.insert("actor_id".into(), Value::Id(id(i % 25)));
            h.insert("field".into(), Value::Str("state_id".into()));
            h.insert("from_value".into(), Value::Str(id(100).to_string()));
            h.insert("to_value".into(), Value::Str(id(101).to_string()));
            h.insert("created_at".into(), Value::Int(1_700_000_000_000));
            a.push(SyncAction {
                sync_id: 1001 + i as i64,
                model: ModelKind::IssueHistory,
                model_id: id(9000 + i),
                action: Action::Insert,
                data: h,
                groups: vec![team],
                row_groups: vec![],
                tx_id: id(5000 + i),
                actor_id: id(i % 25),
                ts: 1_700_000_000_000,
            });
        }
        let last = a.last().map_or(0, |x| x.sync_id);
        out.push(ServerMsg::Delta(Packet {
            from_sync_id: 999 + i as i64,
            to_sync_id: last,
            actions: a,
        }));
        if i % 9 == 0 {
            out.push(ServerMsg::Ack {
                tx_id: id(5000 + i),
                sync_id: 1000 + i as i64,
            });
        }
    }
    let _ = ws;
    out
}

fn main() {
    let msgs = samples();
    let dict = train_dictionary(&msgs, 8 * 1024).expect("train");
    std::fs::write("crates/protocol/dict/tracklet.dict", &dict).expect("write dict");
    let plain = Codec::plain();
    let with = Codec::plain().with_dictionary(dict.clone());
    let (mut a, mut b) = (0usize, 0usize);
    for m in msgs.iter().step_by(7) {
        a += plain.encode(m).unwrap().len();
        b += with.encode(m).unwrap().len();
    }
    println!(
        "dictionary: {} bytes; sampled frames {} → {} bytes ({:.0}% smaller)",
        dict.len(),
        a,
        b,
        100.0 - 100.0 * b as f64 / a as f64
    );
}
