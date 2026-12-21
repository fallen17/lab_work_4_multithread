use std::io::{self, Write};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Priority {
    Readers,
    Writers,
    Fair,
}

impl Priority {
    fn as_str(&self) -> &'static str {
        match self {
            Priority::Readers => "Приоритет читателей",
            Priority::Writers => "Приоритет писателей",
            Priority::Fair => "Справедливый (FIFO)",
        }
    }
}

struct State {
    active_readers: usize,
    waiting_writers: usize,
    active_writer: bool,
    next_ticket: u64,
    serving_ticket: u64,
}

struct ReadersWritersLock {
    state: Mutex<State>,
    cv_readers: Condvar,
    cv_writers: Condvar,
    cv_fair: Condvar,
    priority: Priority,
}

impl ReadersWritersLock {
    fn new(priority: Priority) -> Self {
        Self {
            state: Mutex::new(State {
                active_readers: 0,
                waiting_writers: 0,
                active_writer: false,
                next_ticket: 0,
                serving_ticket: 0,
            }),
            cv_readers: Condvar::new(),
            cv_writers: Condvar::new(),
            cv_fair: Condvar::new(),
            priority,
        }
    }

    fn lock_read(&self) {
        let mut st = self.state.lock().unwrap();
        match self.priority {
            Priority::Readers => {
                while st.active_writer {
                    st = self.cv_readers.wait(st).unwrap();
                }
                st.active_readers += 1;
            }
            Priority::Writers => {
                while st.active_writer || st.waiting_writers > 0 {
                    st = self.cv_readers.wait(st).unwrap();
                }
                st.active_readers += 1;
            }
            Priority::Fair => {
                let my_ticket = st.next_ticket;
                st.next_ticket += 1;
                while my_ticket != st.serving_ticket || st.active_writer {
                    st = self.cv_fair.wait(st).unwrap();
                }
                st.active_readers += 1;
                st.serving_ticket += 1;
                self.cv_fair.notify_all();
            }
        }
    }

    fn unlock_read(&self) {
        let mut st = self.state.lock().unwrap();
        st.active_readers -= 1;
        if st.active_readers == 0 {
            if self.priority == Priority::Fair {
                self.cv_fair.notify_all();
            } else {
                self.cv_writers.notify_one();
            }
        }
    }

    fn lock_write(&self) {
        let mut st = self.state.lock().unwrap();
        if self.priority == Priority::Fair {
            let my_ticket = st.next_ticket;
            st.next_ticket += 1;
            while my_ticket != st.serving_ticket || st.active_writer || st.active_readers > 0 {
                st = self.cv_fair.wait(st).unwrap();
            }
            st.active_writer = true;
        } else {
            st.waiting_writers += 1;
            while st.active_writer || st.active_readers > 0 {
                st = self.cv_writers.wait(st).unwrap();
            }
            st.waiting_writers -= 1;
            st.active_writer = true;
        }
    }

    fn unlock_write(&self) {
        let mut st = self.state.lock().unwrap();
        st.active_writer = false;

        match self.priority {
            Priority::Readers => {
                self.cv_readers.notify_all();
                self.cv_writers.notify_one();
            }
            Priority::Writers => {
                if st.waiting_writers > 0 {
                    self.cv_writers.notify_one();
                } else {
                    self.cv_readers.notify_all();
                }
            }
            Priority::Fair => {
                st.serving_ticket += 1;
                self.cv_fair.notify_all();
            }
        }
    }
}

struct Xorshift32 {
    state: u32,
}

impl Xorshift32 {
    fn new(seed: u32) -> Self {
        Self {
            state: if seed == 0 { 1 } else { seed },
        }
    }

    fn next_range(&mut self, min: u64, max: u64) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        min + ((x as u64) % (max - min + 1))
    }
}

fn read_int(prompt: &str, default_val: usize) -> usize {
    print!("{}", prompt);
    let _ = io::stdout().flush();
    let mut buf = String::new();
    io::stdin().read_line(&mut buf).unwrap();
    buf.trim().parse().unwrap_or(default_val)
}

fn safe_print(print_mtx: &Mutex<()>, msg: &str) {
    let _guard = print_mtx.lock().unwrap();
    println!("{}", msg);
}

fn main() {
    println!("Выберите приоритет:");
    println!("1 - Приоритет читателей");
    println!("2 - Приоритет писателей");
    println!("3 - Справедливый (FIFO) без голодания");
    let choice = read_int("Ваш выбор: ", 1);

    let priority = match choice {
        2 => Priority::Writers,
        3 => Priority::Fair,
        _ => Priority::Readers,
    };

    let num_readers = read_int("Количество читателей (например, 4): ", 4);
    let num_writers = read_int("Количество писателей (например, 2): ", 2);
    let ops_per_thread = read_int("Количество операций на поток (например, 5): ", 5).max(1);

    let rw_lock = Arc::new(ReadersWritersLock::new(priority));
    let shared_data = Arc::new(Mutex::new(0i64));
    let print_mtx = Arc::new(Mutex::new(()));

    let mut handles = Vec::with_capacity(num_readers + num_writers);

    println!("\nЗапуск ({})\n", priority.as_str());
    let start_time = Instant::now();

    for id in 0..num_readers {
        let rw = Arc::clone(&rw_lock);
        let data = Arc::clone(&shared_data);
        let p_mtx = Arc::clone(&print_mtx);

        handles.push(thread::spawn(move || {
            let mut rng = Xorshift32::new(1000 + (id as u32));
            for _ in 0..ops_per_thread {
                rw.lock_read();
                let val = *data.lock().unwrap();
                safe_print(&p_mtx, &format!("[Читатель #{}] читает значение: {}", id, val));
                thread::sleep(Duration::from_millis(rng.next_range(40, 120)));
                rw.unlock_read();

                thread::sleep(Duration::from_millis(rng.next_range(40, 120)));
            }
        }));
    }

    for id in 0..num_writers {
        let rw = Arc::clone(&rw_lock);
        let data = Arc::clone(&shared_data);
        let p_mtx = Arc::clone(&print_mtx);

        handles.push(thread::spawn(move || {
            let mut rng = Xorshift32::new(2000 + (id as u32));
            for _ in 0..ops_per_thread {
                rw.lock_write();
                let val = {
                    let mut guard = data.lock().unwrap();
                    *guard += 1;
                    *guard
                };
                safe_print(
                    &p_mtx,
                    &format!("  >>> [Писатель #{}] ЗАПИСАЛ значение: {}", id, val),
                );
                thread::sleep(Duration::from_millis(rng.next_range(60, 150)));
                rw.unlock_write();

                thread::sleep(Duration::from_millis(rng.next_range(60, 150)));
            }
        }));
    }

    for h in handles {
        h.join().unwrap();
    }

    let elapsed_ms = start_time.elapsed().as_millis();
    let final_val = *shared_data.lock().unwrap();
    let expected = (num_writers * ops_per_thread) as i64;

    println!("\nГотово");
    println!(
        "Итоговое значение shared_data: {} (ожидалось: {})",
        final_val, expected
    );
    println!("Общее время: {} мс", elapsed_ms);
}
