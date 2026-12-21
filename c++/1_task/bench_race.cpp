#include "thread_race.h"
#include <benchmark/benchmark.h>

static const int kThreads = 8;
static const int kSteps = 5000;

static void BM_Mutex(benchmark::State& state) {
    for (auto _ : state) {
        int64_t us = run_race(kThreads, kSteps, SyncType::Mutex, false);
        benchmark::DoNotOptimize(us);
    }
}
BENCHMARK(BM_Mutex);

static void BM_Semaphore(benchmark::State& state) {
    for (auto _ : state) {
        int64_t us = run_race(kThreads, kSteps, SyncType::Semaphore, false);
        benchmark::DoNotOptimize(us);
    }
}
BENCHMARK(BM_Semaphore);

static void BM_SpinLock(benchmark::State& state) {
    for (auto _ : state) {
        int64_t us = run_race(kThreads, kSteps, SyncType::SpinLock, false);
        benchmark::DoNotOptimize(us);
    }
}
BENCHMARK(BM_SpinLock);

static void BM_SpinWait(benchmark::State& state) {
    for (auto _ : state) {
        int64_t us = run_race(kThreads, kSteps, SyncType::SpinWait, false);
        benchmark::DoNotOptimize(us);
    }
}
BENCHMARK(BM_SpinWait);

static void BM_Monitor(benchmark::State& state) {
    for (auto _ : state) {
        int64_t us = run_race(kThreads, kSteps, SyncType::Monitor, false);
        benchmark::DoNotOptimize(us);
    }
}
BENCHMARK(BM_Monitor);

BENCHMARK_MAIN();
