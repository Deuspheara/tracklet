use criterion::{Criterion, criterion_group, criterion_main};
use model::*;
use store_sqlite::SqliteStore;
use sync_client::{LocalStore, PersistBatch};
use uuid::Uuid;

fn rows(n: usize) -> PersistBatch {
    let team = Uuid::from_u128(1);
    let mut b = PersistBatch {
        cursor: Some(1),
        ..Default::default()
    };
    for i in 0..n {
        let id = Uuid::from_u128(i as u128 + 1);
        let f = Issue {
            id,
            team_id: team,
            number: i as i64,
            title: format!("Issue number {i}"),
            description: LoroBytes::default(),
            state_id: Uuid::nil(),
            priority: 1,
            assignee_id: None,
            delegate_agent_id: None,
            label_ids: vec![],
            estimate: None,
            due_date: None,
            parent_id: None,
            project_id: None,
            cycle_id: None,
            sort_key: format!("{i:08}"),
            creator_id: Uuid::nil(),
            created_at: 0,
            archived_at: None,
        }
        .to_fields();
        let mut r = Row::new(ModelKind::Issue, id, f);
        r.groups = vec![team];
        b.rows.insert((ModelKind::Issue, id), Some(r));
    }
    b
}

fn bench(c: &mut Criterion) {
    let dir = std::env::temp_dir().join(format!("tracklet-bench-{}", Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = SqliteStore::open(dir.join("db.sqlite"), Uuid::from_u128(9)).unwrap();
    c.bench_function("sqlite_apply_batch_of_100_updates", |b| {
        b.iter(|| s.apply_sync(rows(100)).unwrap())
    });
    c.bench_function("sqlite_apply_10k_bootstrap", |b| {
        b.iter(|| s.apply_sync(rows(10_000)).unwrap())
    });
    c.bench_function("sqlite_load_10k", |b| {
        b.iter(|| s.load().unwrap().unwrap().rows.len())
    });
    s.close();
}
criterion_group!(benches, bench);
criterion_main!(benches);
