#[test]
fn a_hundred_seeds_converge() {
    for seed in 0..100 {
        sim::run_seed(seed, 800).unwrap_or_else(|e| panic!("{e}"));
    }
}

#[test]
fn same_seed_same_run() {
    let a = sim::run_seed(7, 600).unwrap();
    let b = sim::run_seed(7, 600).unwrap();
    assert_eq!(
        (a.txs, a.nacks, a.resets, a.crashes, a.rows),
        (b.txs, b.nacks, b.resets, b.crashes, b.rows)
    );
}
