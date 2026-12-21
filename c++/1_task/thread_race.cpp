#include "thread_race.h"

#include <barrier>
#include <chrono>
#include <iostream>
#include <random>
#include <thread>
#include <vector>

void SpinLock::lock() {
    while (flag.test_and_set(std::memory_order_acquire)) {
    }
}

void SpinLock::unlock() {
    flag.clear(std::memory_order_release);
}

void SpinWait::spin_once() {
    if (count < 10) {
        ++count;
    } else {
        std::this_thread::yield();
    }
}

void SpinWait::reset() {
    count = 0;
}

void Monitor::enter() {
    std::unique_lock<std::mutex> lock(mtx);
    cv.wait(lock, [this]() { return ready; });
    ready = false;
}

void Monitor::exit() {
    {
        std::lock_guard<std::mutex> lock(mtx);
        ready = true;
    }
    cv.notify_one();
}

std::string sync_type_to_string(SyncType type) {
    switch (type) {
        case SyncType::Mutex:     return "Mutex";
        case SyncType::Semaphore: return "Semaphore";
        case SyncType::SpinLock:  return "SpinLock";
        case SyncType::SpinWait:  return "SpinWait";
        case SyncType::Monitor:   return "Monitor";
        default:                  return "Unknown";
    }
}

static char random_ascii(std::mt19937& gen) {
    std::uniform_int_distribution<int> dist(33, 126);
    return (char)dist(gen);
}

int64_t run_race(int thread_count, int steps, SyncType sync_type, bool print_output) {
    std::mutex mtx_res;
    std::counting_semaphore<1> sem_res(1);
    SpinLock spin_res;
    Monitor mon_res;

    std::atomic<int64_t> winner_id(-1);
    std::mutex mtx_winner;

    char shared_char = '\0';
    uint64_t total_writes = 0;

    std::barrier<> start_barrier(thread_count);
    std::vector<std::thread> threads;
    threads.reserve((size_t)thread_count);

    auto start_time = std::chrono::steady_clock::now();

    for (int i = 0; i < thread_count; ++i) {
        threads.emplace_back([&](int id) {
            std::random_device rd;
            std::mt19937 gen(rd() + (uint32_t)id);

            start_barrier.arrive_and_wait();

            auto do_work = [&](char c) {
                if (print_output) {
                    std::cout << c << std::flush;
                } else {
                    shared_char = c;
                    ++total_writes;
                }
            };

            for (int s = 0; s < steps; ++s) {
                char c = random_ascii(gen);

                if (sync_type == SyncType::Mutex) {
                    std::lock_guard<std::mutex> lock(mtx_res);
                    do_work(c);
                } else if (sync_type == SyncType::Semaphore) {
                    sem_res.acquire();
                    do_work(c);
                    sem_res.release();
                } else if (sync_type == SyncType::SpinLock) {
                    spin_res.lock();
                    do_work(c);
                    spin_res.unlock();
                } else if (sync_type == SyncType::SpinWait) {
                    SpinWait sw;
                    while (!mtx_res.try_lock()) {
                        sw.spin_once();
                    }
                    do_work(c);
                    mtx_res.unlock();
                } else if (sync_type == SyncType::Monitor) {
                    mon_res.enter();
                    do_work(c);
                    mon_res.exit();
                }
            }

            if (print_output) {
                int64_t expected = -1;
                if (winner_id.compare_exchange_strong(expected, (int64_t)id)) {
                    std::lock_guard<std::mutex> lock(mtx_winner);
                    std::cout << "\n[Финиш] Победитель – поток #" << id << "\n";
                }
            }
        }, i);
    }

    for (auto& t : threads) {
        t.join();
    }

    auto end_time = std::chrono::steady_clock::now();
    (void)shared_char;
    (void)total_writes;

    return std::chrono::duration_cast<std::chrono::microseconds>(end_time - start_time).count();
}
