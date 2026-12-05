/// Ten seeds on every change (`SIM_SEEDS` asks for more): the nightly run checks 1,000 seeds with
/// the release build (`cargo run --release -p sim -- --seeds 1000`), the weekly one 10,000.
#[test]
fn the_first_seeds_converge() {
    let seeds = std::env::var("SIM_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10);
    for seed in 0..seeds {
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
