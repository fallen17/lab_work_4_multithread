use criterion::{black_box, criterion_group, criterion_main, Criterion};
use rust_race::thread_race::{run_race, SyncType};

const THREADS: usize = 8;
const STEPS: usize = 5_000;

fn bench_sync_primitives(c: &mut Criterion) {
    let mut group = c.benchmark_group("thread_race");

    let types = [
        ("Mutex", SyncType::Mutex),
        ("Semaphore", SyncType::Semaphore),
        ("SpinLock", SyncType::SpinLock),
        ("SpinWait", SyncType::SpinWait),
        ("Monitor", SyncType::Monitor),
    ];

    for (name, sync_type) in types {
        group.bench_function(name, |b| {
            b.iter(|| black_box(run_race(THREADS, STEPS, sync_type, false)));
        });
    }

    group.finish();
}

criterion_group!(benches, bench_sync_primitives);
criterion_main!(benches);
