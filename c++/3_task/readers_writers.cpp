#include <chrono>
#include <condition_variable>
#include <cstdint>
#include <iostream>
#include <mutex>
#include <random>
#include <string>
#include <thread>
#include <vector>

enum class Priority {
    Readers,
    Writers,
    Fair
};

class ReadersWritersLock {
private:
    std::mutex mtx;
    std::condition_variable cv_readers;
    std::condition_variable cv_writers;
    std::condition_variable cv_fair;

    int active_readers = 0;
    int waiting_writers = 0;
    bool active_writer = false;

    uint64_t next_ticket = 0;
    uint64_t serving_ticket = 0;

    Priority priority;

public:
    explicit ReadersWritersLock(Priority p) : priority(p) {}

    void lock_read() {
        std::unique_lock<std::mutex> lock(mtx);
        if (priority == Priority::Readers) {
            cv_readers.wait(lock, [this]() { return !active_writer; });
            ++active_readers;
        } else if (priority == Priority::Writers) {
            cv_readers.wait(lock, [this]() { return !active_writer && waiting_writers == 0; });
            ++active_readers;
        } else {
            uint64_t my_ticket = next_ticket++;
            cv_fair.wait(lock, [this, my_ticket]() {
                return my_ticket == serving_ticket && !active_writer;
            });
            ++active_readers;
            ++serving_ticket;
            cv_fair.notify_all();
        }
    }

    void unlock_read() {
        std::lock_guard<std::mutex> lock(mtx);
        --active_readers;
        if (active_readers == 0) {
            if (priority == Priority::Fair) {
                cv_fair.notify_all();
            } else {
                cv_writers.notify_one();
            }
        }
    }

    void lock_write() {
        std::unique_lock<std::mutex> lock(mtx);
        if (priority == Priority::Fair) {
            uint64_t my_ticket = next_ticket++;
            cv_fair.wait(lock, [this, my_ticket]() {
                return my_ticket == serving_ticket && !active_writer && active_readers == 0;
            });
            active_writer = true;
        } else {
            ++waiting_writers;
            cv_writers.wait(lock, [this]() { return !active_writer && active_readers == 0; });
            --waiting_writers;
            active_writer = true;
        }
    }

    void unlock_write() {
        std::lock_guard<std::mutex> lock(mtx);
        active_writer = false;

        if (priority == Priority::Readers) {
            cv_readers.notify_all();
            cv_writers.notify_one();
        } else if (priority == Priority::Writers) {
            if (waiting_writers > 0) {
                cv_writers.notify_one();
            } else {
                cv_readers.notify_all();
            }
        } else {
            ++serving_ticket;
            cv_fair.notify_all();
        }
    }
};

std::mutex print_mtx;

void safe_print(const std::string& msg) {
    std::lock_guard<std::mutex> lock(print_mtx);
    std::cout << msg << "\n";
}

const char* priority_to_string(Priority p) {
    switch (p) {
        case Priority::Readers: return "Приоритет читателей";
        case Priority::Writers: return "Приоритет писателей";
        case Priority::Fair:    return "Справедливый (FIFO)";
        default:                return "Неизвестно";
    }
}

int main() {
    int choice = 0;
    int num_readers = 4;
    int num_writers = 2;
    int ops_per_thread = 5;

    std::cout << "Выберите приоритет:\n";
    std::cout << "1 - Приоритет читателей\n";
    std::cout << "2 - Приоритет писателей\n";
    std::cout << "3 - Справедливый (FIFO) без голодания\n";
    std::cout << "Ваш выбор: ";
    std::cin >> choice;

    Priority priority = Priority::Readers;
    if (choice == 2) {
        priority = Priority::Writers;
    } else if (choice == 3) {
        priority = Priority::Fair;
    }

    std::cout << "Количество читателей (например, 4): ";
    std::cin >> num_readers;
    std::cout << "Количество писателей (например, 2): ";
    std::cin >> num_writers;
    std::cout << "Количество операций на поток (например, 5): ";
    std::cin >> ops_per_thread;

    if (num_readers < 0) num_readers = 0;
    if (num_writers < 0) num_writers = 0;
    if (ops_per_thread < 1) ops_per_thread = 1;

    ReadersWritersLock rw_lock(priority);
    int64_t shared_data = 0;

    std::vector<std::thread> threads;
    threads.reserve((size_t)(num_readers + num_writers));

    std::cout << "\nЗапуск (" << priority_to_string(priority) << ")\n\n";

    auto start_time = std::chrono::steady_clock::now();

    for (int i = 0; i < num_readers; ++i) {
        threads.emplace_back([&, id = i]() {
            std::mt19937 gen(1000 + (uint32_t)id);
            std::uniform_int_distribution<int> sleep_dist(40, 120);

            for (int op = 0; op < ops_per_thread; ++op) {
                rw_lock.lock_read();
                int64_t val = shared_data;
                safe_print("[Читатель #" + std::to_string(id) + "] читает значение: " + std::to_string(val));
                std::this_thread::sleep_for(std::chrono::milliseconds(sleep_dist(gen)));
                rw_lock.unlock_read();

                std::this_thread::sleep_for(std::chrono::milliseconds(sleep_dist(gen)));
            }
        });
    }

    for (int i = 0; i < num_writers; ++i) {
        threads.emplace_back([&, id = i]() {
            std::mt19937 gen(2000 + (uint32_t)id);
            std::uniform_int_distribution<int> sleep_dist(60, 150);

            for (int op = 0; op < ops_per_thread; ++op) {
                rw_lock.lock_write();
                ++shared_data;
                int64_t val = shared_data;
                safe_print("  >>> [Писатель #" + std::to_string(id) + "] ЗАПИСАЛ значение: " + std::to_string(val));
                std::this_thread::sleep_for(std::chrono::milliseconds(sleep_dist(gen)));
                rw_lock.unlock_write();

                std::this_thread::sleep_for(std::chrono::milliseconds(sleep_dist(gen)));
            }
        });
    }

    for (auto& t : threads) {
        t.join();
    }

    auto end_time = std::chrono::steady_clock::now();
    int64_t elapsed_ms = std::chrono::duration_cast<std::chrono::milliseconds>(end_time - start_time).count();

    std::cout << "\nГотово\n";
    std::cout << "Итоговое значение shared_data: " << shared_data
              << " (ожидалось: " << (int64_t)(num_writers * ops_per_thread) << ")\n";
    std::cout << "Общее время: " << elapsed_ms << " мс\n";

    return 0;
}
