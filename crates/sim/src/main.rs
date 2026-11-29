use clap::Parser;
use std::time::Instant;

#[derive(Parser)]
#[command(about = "Deterministic multi-client sync simulation")]
struct Args {
    /// Number of seeds to run (starting at --start).
    #[arg(long, default_value_t = 1000)]
    seeds: u64,
    #[arg(long, default_value_t = 0)]
    start: u64,
    /// Run exactly this seed (reproduce a failure).
    #[arg(long)]
    seed: Option<u64>,
    /// Ticks (2 ms of virtual time each) of chaos per seed.
    #[arg(long, default_value_t = 1500)]
    ticks: u64,
    /// 100,000 seeds.
    #[arg(long)]
    long: bool,
    #[arg(long, default_value_t = 0)]
    threads: usize,
}

fn main() {
    let a = Args::parse();
    let (start, n) = match a.seed {
        Some(s) => (s, 1),
        None if a.long => (a.start, 100_000),
        None => (a.start, a.seeds),
    };
    let threads = if a.threads == 0 {
        std::thread::available_parallelism().map_or(4, |n| n.get())
    } else {
        a.threads
    };
    let t0 = Instant::now();
    let next = std::sync::atomic::AtomicU64::new(0);
    let failures = std::sync::Mutex::new(Vec::<String>::new());
    let totals = std::sync::Mutex::new(sim::Report::default());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    if i >= n {
                        break;
                    }
                    let seed = start + i;
                    let r = std::panic::catch_unwind(|| sim::run_seed(seed, a.ticks));
                    match r {
                        Ok(Ok(rep)) => {
                            let mut t = totals.lock().unwrap();
                            t.txs += rep.txs;
                            t.nacks += rep.nacks;
                            t.resets += rep.resets;
                            t.partitions += rep.partitions;
                            t.crashes += rep.crashes;
                            t.bootstraps += rep.bootstraps;
                            t.covering += rep.covering;
                            t.bus_drops += rep.bus_drops;
                            t.gap_requests += rep.gap_requests;
                            t.clients += rep.clients;
                        }
                        Ok(Err(e)) => failures.lock().unwrap().push(e),
                        Err(_) => failures
                            .lock()
                            .unwrap()
                            .push(format!("seed {seed}: panicked")),
                    }
                }
            });
        }
    });
    let f = failures.into_inner().unwrap();
    let t = totals.into_inner().unwrap();
    println!(
        "{} seeds in {:.1}s on {} threads | clients {} txs {} nacks {} resets {} partitions {} crashes {} bootstraps {} group-snapshots {} bus-drops {} range-requests {}",
        n,
        t0.elapsed().as_secs_f64(),
        threads,
        t.clients,
        t.txs,
        t.nacks,
        t.resets,
        t.partitions,
        t.crashes,
        t.bootstraps,
        t.covering,
        t.bus_drops,
        t.gap_requests
    );
    if !f.is_empty() {
        for e in f.iter().take(5) {
            eprintln!("FAIL {e}");
        }
        eprintln!(
            "{} failing seeds; reproduce with: cargo run -p sim --release -- --seed <N>",
            f.len()
        );
        std::process::exit(1);
    }
    println!("all invariants held");
}
