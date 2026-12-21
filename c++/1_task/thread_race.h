#pragma once

#include <atomic>
#include <condition_variable>
#include <cstdint>
#include <mutex>
#include <semaphore>
#include <string>

// Простой SpinLock на основе atomic_flag
class SpinLock {
private:
    std::atomic_flag flag = ATOMIC_FLAG_INIT;

public:
    void lock();
    void unlock();
};

// SpinWait: активное ожидание с последующей уступкой кванта CPU
class SpinWait {
private:
    int count = 0;

public:
    void spin_once();
    void reset();
};

// Monitor: комбинация мьютекса и условной переменной
class Monitor {
private:
    std::mutex mtx;
    std::condition_variable cv;
    bool ready = true;

public:
    void enter();
    void exit();
};

enum class SyncType {
    Mutex,
    Semaphore,
    SpinLock,
    SpinWait,
    Monitor
};

std::string sync_type_to_string(SyncType type);

// Запуск гонки потоков.
// print_output = true  -> вывод символов в консоль (наглядная гонка).
// print_output = false -> запись в общий буфер (честный замер скорости примитива).
// Возвращает время выполнения в микросекундах (std::chrono::steady_clock).
int64_t run_race(int thread_count, int steps, SyncType sync_type, bool print_output);
