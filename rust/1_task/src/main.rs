use rust_race::thread_race::{run_race, sync_type_to_string, SyncType};

fn main() {
    let threads = 8;
    let steps_visual = 50;
    let steps_bench = 10_000;
    let runs = 5;

    let types = [
        SyncType::Mutex,
        SyncType::Semaphore,
        SyncType::SpinLock,
        SyncType::SpinWait,
        SyncType::Monitor,
    ];

    println!("1. Наглядная гонка (вывод в консоль)");
    for &t in &types {
        println!("\n--- {} ---", sync_type_to_string(t));
        let us = run_race(threads, steps_visual, t, true);
        println!("Время (с stdout): {} мкс", us);
    }

    println!(
        "\n2. Замер std::time::Instant (без stdout, среднее по {} запускам)",
        runs
    );
    for &t in &types {
        let mut sum_us: i64 = 0;
        for _ in 0..runs {
            sum_us += run_race(threads, steps_bench, t, false);
        }
        let avg_us = sum_us / (runs as i64);
        println!("{}:\t{} мкс", sync_type_to_string(t), avg_us);
    }
}
