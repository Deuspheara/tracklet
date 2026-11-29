use criterion::{Criterion, criterion_group, criterion_main};
use model::*;
use sync_client::*;
use uuid::Uuid;

fn issue(i: u128, team: Uuid) -> Row {
    let f = Issue {
        id: Uuid::from_u128(i),
        team_id: team,
        number: i as i64,
        title: format!("Issue {i}"),
        description: LoroBytes::default(),
        state_id: Uuid::from_u128(i % 5),
        priority: (i % 5) as i64,
        assignee_id: Some(Uuid::from_u128(i % 25)),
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
    let mut r = Row::new(ModelKind::Issue, Uuid::from_u128(i), f);
    r.groups = vec![team];
    r
}

fn bench(c: &mut Criterion) {
    let team = Uuid::from_u128(999_999);
    let mut pool = Pool::new();
    for i in 0..10_000 {
        pool.set(issue(i, team));
    }
    pool.take_changes();
    let mut q = LiveQuery::new(
        ModelKind::Issue,
        |r| r.int("priority") < 3,
        |a, b| a.str("sort_key").cmp(b.str("sort_key")),
    );
    q.fill(&pool);

    c.bench_function("pool_apply_update_10k", |b| {
        let mut n = 0u128;
        b.iter(|| {
            n = (n + 7919) % 10_000;
            let mut r = issue(n, team);
            r.fields
                .insert("title".into(), Value::Str(format!("edited {n}")));
            pool.set(r);
            pool.take_changes();
        })
    });
    c.bench_function("live_query_incremental_update_10k", |b| {
        let mut n = 0u128;
        b.iter(|| {
            n = (n + 104_729) % 10_000;
            let mut r = issue(n, team);
            r.fields
                .insert("priority".into(), Value::Int((n % 4) as i64));
            pool.set(r);
            let ch = pool.take_changes();
            q.apply(&pool, &ch);
        })
    });
    c.bench_function("live_query_full_fill_10k", |b| b.iter(|| q.fill(&pool)));
    c.bench_function("index_lookup_by_assignee", |b| {
        b.iter(|| {
            pool.by_index(ModelKind::Issue, "assignee_id", Uuid::from_u128(3))
                .count()
        })
    });
}
criterion_group!(benches, bench);
criterion_main!(benches);
