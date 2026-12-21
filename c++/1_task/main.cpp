#include "thread_race.h"

#include <iostream>
#include <vector>

int main() {
    const int threads = 8;
    const int steps_visual = 50;
    const int steps_bench = 10000;
    const int runs = 5;

    std::vector<SyncType> types = {
        SyncType::Mutex,
        SyncType::Semaphore,
        SyncType::SpinLock,
        SyncType::SpinWait,
        SyncType::Monitor
    };

    std::cout << "1. Наглядная гонка (вывод в консоль)\n";
    for (SyncType t : types) {
        std::cout << "\n--- " << sync_type_to_string(t) << " ---\n";
        int64_t us = run_race(threads, steps_visual, t, true);
        std::cout << "Время (с std::cout): " << us << " мкс\n";
    }

    std::cout << "\n2. Замер std::chrono::steady_clock (без std::cout, среднее по "
              << runs << " запускам)\n";
    for (SyncType t : types) {
        int64_t sum_us = 0;
        for (int r = 0; r < runs; ++r) {
            sum_us += run_race(threads, steps_bench, t, false);
        }
        int64_t avg_us = sum_us / (int64_t)runs;
        std::cout << sync_type_to_string(t) << ":\t" << avg_us << " мкс\n";
    }

    return 0;
}
