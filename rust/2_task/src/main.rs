use regex::Regex;
use std::io::{self, Write};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

struct Product {
    code: String,
    quantity: i32,
    price: f64,
}

struct Xorshift64 {
    state: u64,
}

impl Xorshift64 {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 1 } else { seed },
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    fn next_range(&mut self, min: u64, max: u64) -> u64 {
        min + (self.next_u64() % (max - min + 1))
    }

    fn next_f64(&mut self, min: f64, max: f64) -> f64 {
        let frac = (self.next_u64() as f64) / (u64::MAX as f64);
        min + frac * (max - min)
    }
}

fn generate_products(count: usize) -> Vec<Product> {
    let prefixes = ["EL", "FD", "CL", "TV", "BK", "GM", "SP", "HM"];
    let mut items = Vec::with_capacity(count);
    let mut rng = Xorshift64::new(42);

    for _ in 0..count {
        let pref = prefixes[rng.next_range(0, (prefixes.len() - 1) as u64) as usize];
        let num = rng.next_range(1000, 9999);
        let qty = rng.next_range(1, 50) as i32;
        let price = rng.next_f64(50.0, 5000.0);

        items.push(Product {
            code: format!("{}-{}", pref, num),
            quantity: qty,
            price,
        });
    }

    items
}

fn process_slice(items: &[Product], pattern: &Regex) -> (f64, u64) {
    let mut local_cost = 0.0;
    let mut local_matches: u64 = 0;

    for item in items {
        if pattern.is_match(&item.code) {
            local_cost += item.price * (item.quantity as f64);
            local_matches += 1;
        }
    }

    (local_cost, local_matches)
}

fn read_input(prompt: &str) -> String {
    print!("{}", prompt);
    let _ = io::stdout().flush();
    let mut buf = String::new();
    io::stdin().read_line(&mut buf).unwrap();
    buf.trim().to_string()
}

fn main() {
    let array_size: usize = read_input("Введите размер массива данных (например, 500000): ")
        .parse()
        .unwrap_or(100_000);

    let mut thread_count: usize = read_input("Введите количество потоков (например, 4): ")
        .parse()
        .unwrap_or(1);

    if thread_count == 0 {
        thread_count = 1;
    }
    if thread_count > array_size {
        thread_count = if array_size > 0 { array_size } else { 1 };
    }

    let pattern_str = read_input(
        "Введите регулярное выражение Ш (например, ^EL-.*$ или ^(EL|TV)-[0-5].*$): ",
    );

    let pattern = match Regex::new(&pattern_str) {
        Ok(re) => re,
        Err(e) => {
            eprintln!("Ошибка в регулярном выражении: {}", e);
            return;
        }
    };

    println!("\nГенерация {} товаров...", array_size);
    let products = generate_products(array_size);

    let t1_start = Instant::now();
    let (single_cost, single_matches) = process_slice(&products, &pattern);
    let single_ms = t1_start.elapsed().as_millis();

    let shared_products = Arc::new(products);
    let shared_pattern = Arc::new(pattern);

    let chunk_size = shared_products.len() / thread_count;
    let remainder = shared_products.len() % thread_count;

    let t2_start = Instant::now();

    let mut handles = Vec::with_capacity(thread_count);
    let mut begin = 0;

    for t in 0..thread_count {
        let extra = if t < remainder { 1 } else { 0 };
        let end = begin + chunk_size + extra;

        let prod_ref = Arc::clone(&shared_products);
        let pat_ref = Arc::clone(&shared_pattern);

        handles.push(thread::spawn(move || {
            process_slice(&prod_ref[begin..end], &pat_ref)
        }));

        begin = end;
    }

    let mut multi_cost = 0.0;
    let mut multi_matches: u64 = 0;
    for h in handles {
        let (part_cost, part_matches) = h.join().unwrap();
        multi_cost += part_cost;
        multi_matches += part_matches;
    }

    let multi_ms = t2_start.elapsed().as_millis();

    println!("\nРезультаты");
    println!("Совпадений найдено (1 поток):  {}", single_matches);
    println!("Общая стоимость (1 поток):     {:.2}", single_cost);
    println!("Время без многопоточности:     {} мс\n", single_ms);

    println!("Совпадений найдено ({} потоков): {}", thread_count, multi_matches);
    println!("Общая стоимость ({} потоков):    {:.2}", thread_count, multi_cost);
    println!("Время с многопоточностью:      {} мс", multi_ms);

    if multi_ms > 0 {
        let speedup = (single_ms as f64) / (multi_ms as f64);
        println!("Ускорение:                     {:.2}x", speedup);
    }
}
