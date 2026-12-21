#include <chrono>
#include <cstdint>
#include <iomanip>
#include <iostream>
#include <random>
#include <regex>
#include <string>
#include <thread>
#include <vector>

struct Product {
    std::string code;
    int32_t quantity;
    double price;
};

std::vector<Product> generate_products(size_t count) {
    std::vector<Product> items;
    items.reserve(count);

    const std::string prefixes[] = {"EL", "FD", "CL", "TV", "BK", "GM", "SP", "HM"};
    const size_t prefix_count = sizeof(prefixes) / sizeof(prefixes[0]);

    std::mt19937 gen(42);
    std::uniform_int_distribution<size_t> pref_dist(0, prefix_count - 1);
    std::uniform_int_distribution<int> num_dist(1000, 9999);
    std::uniform_int_distribution<int32_t> qty_dist(1, 50);
    std::uniform_real_distribution<double> price_dist(50.0, 5000.0);

    for (size_t i = 0; i < count; ++i) {
        std::string code = prefixes[pref_dist(gen)] + "-" + std::to_string(num_dist(gen));
        items.push_back(Product{code, qty_dist(gen), price_dist(gen)});
    }

    return items;
}

void process_range(
    const std::vector<Product>& items,
    size_t begin,
    size_t end,
    const std::regex& pattern,
    double& out_total_cost,
    uint64_t& out_matches
) {
    double local_cost = 0.0;
    uint64_t local_matches = 0;

    for (size_t i = begin; i < end; ++i) {
        if (std::regex_match(items[i].code, pattern)) {
            local_cost += items[i].price * (double)items[i].quantity;
            ++local_matches;
        }
    }

    out_total_cost = local_cost;
    out_matches = local_matches;
}

int main() {
    size_t array_size = 0;
    size_t thread_count = 0;
    std::string pattern_str;

    std::cout << "Введите размер массива данных (например, 500000): ";
    std::cin >> array_size;

    std::cout << "Введите количество потоков (например, 4): ";
    std::cin >> thread_count;

    if (thread_count == 0) {
        thread_count = 1;
    }
    if (thread_count > array_size) {
        thread_count = array_size > 0 ? array_size : 1;
    }

    std::cout << "Введите регулярное выражение Ш (например, ^EL-.*$ или ^(EL|TV)-[0-5].*$): ";
    std::cin >> pattern_str;

    std::regex pattern;
    try {
        pattern = std::regex(pattern_str);
    } catch (const std::regex_error& e) {
        std::cerr << "Ошибка в регулярном выражении: " << e.what() << "\n";
        return 1;
    }

    std::cout << "\nГенерация " << array_size << " товаров...\n";
    std::vector<Product> products = generate_products(array_size);

    double single_cost = 0.0;
    uint64_t single_matches = 0;

    auto t1_start = std::chrono::steady_clock::now();
    process_range(products, 0, products.size(), pattern, single_cost, single_matches);
    auto t1_end = std::chrono::steady_clock::now();
    int64_t single_ms = std::chrono::duration_cast<std::chrono::milliseconds>(t1_end - t1_start).count();

    std::vector<std::thread> threads;
    std::vector<double> partial_costs(thread_count, 0.0);
    std::vector<uint64_t> partial_matches(thread_count, 0);
    threads.reserve(thread_count);

    size_t chunk_size = products.size() / thread_count;
    size_t remainder = products.size() % thread_count;

    auto t2_start = std::chrono::steady_clock::now();

    size_t begin = 0;
    for (size_t t = 0; t < thread_count; ++t) {
        size_t end = begin + chunk_size + (t < remainder ? 1 : 0);

        threads.emplace_back(
            process_range,
            std::cref(products),
            begin,
            end,
            std::cref(pattern),
            std::ref(partial_costs[t]),
            std::ref(partial_matches[t])
        );

        begin = end;
    }

    for (auto& th : threads) {
        th.join();
    }

    double multi_cost = 0.0;
    uint64_t multi_matches = 0;
    for (size_t t = 0; t < thread_count; ++t) {
        multi_cost += partial_costs[t];
        multi_matches += partial_matches[t];
    }

    auto t2_end = std::chrono::steady_clock::now();
    int64_t multi_ms = std::chrono::duration_cast<std::chrono::milliseconds>(t2_end - t2_start).count();

    std::cout << std::fixed << std::setprecision(2);
    std::cout << "\nРезультаты\n";
    std::cout << "Совпадений найдено (1 поток):  " << single_matches << "\n";
    std::cout << "Общая стоимость (1 поток):     " << single_cost << "\n";
    std::cout << "Время без многопоточности:     " << single_ms << " мс\n\n";

    std::cout << "Совпадений найдено (" << thread_count << " потоков): " << multi_matches << "\n";
    std::cout << "Общая стоимость (" << thread_count << " потоков):    " << multi_cost << "\n";
    std::cout << "Время с многопоточностью:      " << multi_ms << " мс\n";

    if (multi_ms > 0) {
        double speedup = (double)single_ms / (double)multi_ms;
        std::cout << "Ускорение:                     " << speedup << "x\n";
    }

    return 0;
}
