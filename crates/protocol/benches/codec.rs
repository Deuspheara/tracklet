use criterion::{Criterion, criterion_group, criterion_main};
use protocol::*;

fn bench(c: &mut Criterion) {
    let msg = ServerMsg::Delta(Packet {
        from_sync_id: 1,
        to_sync_id: 2,
        actions: vec![SyncAction {
            sync_id: 2,
            model: model::ModelKind::Issue,
            model_id: uuid::Uuid::from_u128(1),
            action: Action::Update,
            data: model::Fields::from([("priority".to_string(), model::Value::Int(2))]),
            groups: vec![uuid::Uuid::from_u128(2)],
            row_groups: vec![],
            tx_id: uuid::Uuid::from_u128(3),
            actor_id: uuid::Uuid::from_u128(4),
            ts: 1_700_000_000_000,
        }],
    });
    let plain = Codec::plain();
    let dict = Codec::default();
    let frame_p = plain.encode(&msg).unwrap();
    let frame_d = dict.encode(&msg).unwrap();
    c.bench_function("codec_encode_small_plain", |b| {
        b.iter(|| plain.encode(&msg).unwrap())
    });
    c.bench_function("codec_encode_small_dict", |b| {
        b.iter(|| dict.encode(&msg).unwrap())
    });
    c.bench_function("codec_decode_small_plain", |b| {
        b.iter(|| plain.decode::<ServerMsg>(&frame_p).unwrap())
    });
    c.bench_function("codec_decode_small_dict", |b| {
        b.iter(|| dict.decode::<ServerMsg>(&frame_d).unwrap())
    });
    let big = ServerMsg::Delta(Packet {
        from_sync_id: 0,
        to_sync_id: 500,
        actions: (0..500)
            .map(|i| SyncAction {
                sync_id: i,
                model: model::ModelKind::Issue,
                model_id: uuid::Uuid::from_u128(i as u128),
                action: Action::Update,
                data: model::Fields::from([(
                    "title".to_string(),
                    model::Value::Str(format!("Issue {i}")),
                )]),
                groups: vec![uuid::Uuid::from_u128(2)],
                row_groups: vec![],
                tx_id: uuid::Uuid::from_u128(3),
                actor_id: uuid::Uuid::from_u128(4),
                ts: 1_700_000_000_000,
            })
            .collect(),
    });
    c.bench_function("codec_encode_500_actions", |b| {
        b.iter(|| dict.encode(&big).unwrap())
    });
}
criterion_group!(benches, bench);
criterion_main!(benches);
