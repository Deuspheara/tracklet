use super::*;
use model::*;
use proptest::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn sample_action() -> SyncAction {
    let mut data = Fields::new();
    data.insert("title".into(), Value::Str("Fix login".into()));
    data.insert("priority".into(), Value::Int(2));
    data.insert("assignee_id".into(), Value::Null);
    SyncAction {
        sync_id: 42,
        model: ModelKind::Issue,
        model_id: id(1),
        action: Action::Update,
        data,
        groups: vec![id(2)],
        row_groups: vec![],
        tx_id: id(3),
        actor_id: id(4),
        ts: 1_700_000_000_000,
    }
}

#[test]
fn snapshot_encoded_frames() {
    let c = Codec::default().json_debug(true);
    insta::assert_snapshot!(
        "delta_json",
        String::from_utf8_lossy(
            &c.encode(&ServerMsg::Delta(Packet {
                from_sync_id: 41,
                to_sync_id: 42,
                actions: vec![sample_action()]
            }))
            .unwrap()[1..]
        )
        .to_string()
    );
    let pkt = ServerMsg::Delta(Packet {
        from_sync_id: 41,
        to_sync_id: 42,
        actions: vec![sample_action()],
    });
    insta::assert_snapshot!("delta_frame", hex(&rmp_serde::to_vec_named(&pkt).unwrap()));
    let tx = ClientMsg::Tx(Transaction {
        tx_id: id(9),
        ops: vec![Op::Update {
            model: ModelKind::Issue,
            id: id(1),
            fields: BTreeMap::from([("priority".to_string(), Value::Int(1))]),
        }],
        client_ts: 5,
    });
    insta::assert_snapshot!("tx_frame", hex(&rmp_serde::to_vec_named(&tx).unwrap()));
    insta::assert_snapshot!(
        "ack_frame",
        hex(&rmp_serde::to_vec_named(&ServerMsg::Ack {
            tx_id: id(9),
            sync_id: 7
        })
        .unwrap())
    );
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[test]
fn roundtrip_plain_compressed_and_json() {
    let big = ServerMsg::Delta(Packet {
        from_sync_id: 0,
        to_sync_id: 100,
        actions: (0..100).map(|_| sample_action()).collect(),
    });
    for c in [Codec::default(), Codec::default().json_debug(true)] {
        let f = c.encode(&big).unwrap();
        assert_eq!(c.decode::<ServerMsg>(&f).unwrap(), big);
    }
    let f = Codec::plain().encode(&big).unwrap();
    assert_eq!(f[0] & 1, 1, "large frames are compressed");
    let small = ServerMsg::Pong(1);
    assert_eq!(Codec::plain().encode(&small).unwrap()[0], 0);
}

#[test]
fn dictionary_roundtrip_and_shrinks_small_messages() {
    let samples: Vec<ServerMsg> = (0..2000)
        .map(|i| {
            let mut a = sample_action();
            a.sync_id = i;
            a.model_id = Uuid::from_u128(i as u128 * 7919);
            ServerMsg::Delta(Packet {
                from_sync_id: i - 1,
                to_sync_id: i,
                actions: vec![a],
            })
        })
        .collect();
    let dict = train_dictionary(&samples, 4096).unwrap();
    let plain = Codec::plain();
    let with = Codec::plain().with_dictionary(dict);
    let m = &samples[1234];
    let a = plain.encode(m).unwrap();
    let b = with.encode(m).unwrap();
    assert!(b.len() < a.len(), "dict {} < plain {}", b.len(), a.len());
    assert_eq!(with.decode::<ServerMsg>(&b).unwrap(), *m);
    assert!(plain.decode::<ServerMsg>(&b).is_err());
}

// An old client only knows the v1 shape of Presence; a new server adds fields.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct PresenceV1 {
    user_id: Uuid,
    issue_id: Option<Uuid>,
}
#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct PresenceV2 {
    user_id: Uuid,
    issue_id: Option<Uuid>,
    #[serde(default)]
    typing: bool,
    #[serde(default)]
    color: Option<String>,
}

#[test]
fn old_client_reads_new_server_and_vice_versa() {
    let c = Codec::default();
    let new = PresenceV2 {
        user_id: id(1),
        issue_id: None,
        typing: true,
        color: Some("red".into()),
    };
    let frame = c.encode(&new).unwrap();
    let old: PresenceV1 = c.decode(&frame).expect("unknown fields are ignored");
    assert_eq!(
        old,
        PresenceV1 {
            user_id: id(1),
            issue_id: None
        }
    );
    let frame = c.encode(&old).unwrap();
    let back: PresenceV2 = c.decode(&frame).expect("missing fields take defaults");
    assert!(!back.typing && back.color.is_none());
}

// The model names a build from before `Reaction` knows (a subset is enough to show the rule).
#[derive(Deserialize, Debug)]
enum ModelKindBeforeReactions {
    Issue,
}
#[derive(Deserialize, Debug)]
struct ActionBeforeReactions {
    model: ModelKindBeforeReactions,
}
#[derive(Deserialize, Debug)]
struct PacketBeforeReactions {
    to_sync_id: i64,
    actions: Vec<ActionBeforeReactions>,
}

/// A new model name breaks the whole packet for an older peer, which is why the server drops the
/// actions such a peer does not know (`ClientSchema`) and keeps the sync-id range.
#[test]
fn an_older_client_decodes_packets_only_without_newer_models() {
    let c = Codec::default();
    let mut reaction = sample_action();
    reaction.model = ModelKind::Reaction;
    let mut packet = Packet {
        from_sync_id: 40,
        to_sync_id: 43,
        actions: vec![sample_action(), reaction],
    };
    let mixed = c.encode(&packet).unwrap();
    assert!(c.decode::<PacketBeforeReactions>(&mixed).is_err());
    assert_eq!(c.decode::<Packet>(&mixed).unwrap(), packet);
    packet
        .actions
        .retain(|a| ClientSchema::LEGACY.knows(a.model));
    let old: PacketBeforeReactions = c.decode(&c.encode(&packet).unwrap()).unwrap();
    assert_eq!((old.to_sync_id, old.actions.len()), (43, 1));
    assert!(matches!(
        old.actions[0].model,
        ModelKindBeforeReactions::Issue
    ));
    assert_eq!(
        PROTOCOL_VERSION, 1,
        "additive: the wire version is unchanged"
    );
}

#[test]
fn length_prefixed_streaming() {
    let mut buf = Vec::new();
    write_length_prefixed(&mut buf, b"abc");
    write_length_prefixed(&mut buf, b"de");
    let mut partial = buf[..5].to_vec();
    assert!(read_length_prefixed(&mut partial).is_none());
    assert_eq!(read_length_prefixed(&mut buf).unwrap(), b"abc");
    assert_eq!(read_length_prefixed(&mut buf).unwrap(), b"de");
    assert!(read_length_prefixed(&mut buf).is_none());
}

fn arb_value() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::Int),
        ".{0,40}".prop_map(Value::Str),
        any::<u128>().prop_map(|n| Value::Id(Uuid::from_u128(n))),
        proptest::collection::vec(any::<u128>().prop_map(Uuid::from_u128), 0..5)
            .prop_map(Value::Ids),
        proptest::collection::vec(any::<u8>(), 0..300).prop_map(Value::Bytes),
    ]
}

proptest! {
    #[test]
    fn codec_roundtrip(fields in proptest::collection::btree_map("[a-z_]{1,10}", arb_value(), 0..8), sid in any::<i64>()) {
        let mut a = sample_action();
        a.data = fields;
        a.sync_id = sid;
        let m = ServerMsg::Delta(Packet { from_sync_id: sid.wrapping_sub(1), to_sync_id: sid, actions: vec![a] });
        let c = Codec::default();
        prop_assert_eq!(c.decode::<ServerMsg>(&c.encode(&m).unwrap()).unwrap(), m);
    }
}
