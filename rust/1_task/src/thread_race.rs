use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Barrier, Condvar, Mutex};
use std::thread;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

// --- Простой SpinLock на основе AtomicBool ---
pub struct SpinLock {
    flag: AtomicBool,
}

impl SpinLock {
    pub fn new() -> Self {
        Self {
            flag: AtomicBool::new(false),
        }
    }

    pub fn lock(&self) {
        while self
            .flag
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            std::hint::spin_loop();
        }
    }

    pub fn unlock(&self) {
        self.flag.store(false, Ordering::Release);
    }
}

// --- SpinWait: активное ожидание с последующей уступкой кванта CPU ---
pub struct SpinWait {
    count: usize,
}

impl SpinWait {
    pub fn new() -> Self {
        Self { count: 0 }
    }

    pub fn spin_once(&mut self) {
        if self.count < 10 {
            self.count += 1;
            std::hint::spin_loop();
        } else {
            thread::yield_now();
        }
    }
}

// --- Бинарный Semaphore на основе Mutex + Condvar ---
pub struct Semaphore {
    state: Mutex<usize>,
    cvar: Condvar,
}

impl Semaphore {
    pub fn new(initial: usize) -> Self {
        Self {
            state: Mutex::new(initial),
            cvar: Condvar::new(),
        }
    }

    pub fn acquire(&self) {
        let mut count = self.state.lock().unwrap();
        while *count == 0 {
            count = self.cvar.wait(count).unwrap();
        }
        *count -= 1;
    }

    pub fn release(&self) {
        let mut count = self.state.lock().unwrap();
        *count += 1;
        self.cvar.notify_one();
    }
}

// --- Monitor: комбинация мьютекса и условной переменной ---
pub struct Monitor {
    ready: Mutex<bool>,
    cvar: Condvar,
}

impl Monitor {
    pub fn new() -> Self {
        Self {
            ready: Mutex::new(true),
            cvar: Condvar::new(),
        }
    }

    pub fn enter(&self) {
        let mut flag = self.ready.lock().unwrap();
        while !*flag {
            flag = self.cvar.wait(flag).unwrap();
        }
        *flag = false;
    }

    pub fn exit(&self) {
        let mut flag = self.ready.lock().unwrap();
        *flag = true;
        self.cvar.notify_one();
    }
}

#[derive(Clone, Copy)]
pub enum SyncType {
    Mutex,
    Semaphore,
    SpinLock,
    SpinWait,
    Monitor,
}

pub fn sync_type_to_string(sync_type: SyncType) -> &'static str {
    match sync_type {
        SyncType::Mutex => "Mutex",
        SyncType::Semaphore => "Semaphore",
        SyncType::SpinLock => "SpinLock",
        SyncType::SpinWait => "SpinWait",
        SyncType::Monitor => "Monitor",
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

    fn next_ascii(&mut self) -> char {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        let code = 33 + (x % 94); // печатные символы ASCII (33..=126)
        code as u8 as char
    }
}

struct SharedState {
    mtx_res: Mutex<(char, u64)>,
    sem_res: Semaphore,
    spin_res: SpinLock,
    mon_res: Monitor,
    winner_id: AtomicI64,
    mtx_winner: Mutex<()>,
}

pub fn run_race(thread_count: usize, steps: usize, sync_type: SyncType, print_output: bool) -> i64 {
    let barrier = Arc::new(Barrier::new(thread_count));
    let shared = Arc::new(SharedState {
        mtx_res: Mutex::new(('\0', 0)),
        sem_res: Semaphore::new(1),
        spin_res: SpinLock::new(),
        mon_res: Monitor::new(),
        winner_id: AtomicI64::new(-1),
        mtx_winner: Mutex::new(()),
    });

    let mut handles = Vec::with_capacity(thread_count);
    let start_time = Instant::now();

    for i in 0..thread_count {
        let barrier_clone = Arc::clone(&barrier);
        let shared_clone = Arc::clone(&shared);

        handles.push(thread::spawn(move || {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .subsec_nanos();
            let mut rng = Xorshift32::new(nanos.wrapping_add(i as u32 * 2654435761));

            // Барьер для одновременного старта всех потоков
            barrier_clone.wait();

            let do_work = |c: char| {
                if print_output {
                    print!("{}", c);
                    let _ = io::stdout().flush();
                } else {
                    std::hint::black_box(c);
                }
            };

            for _ in 0..steps {
                let c = rng.next_ascii();

                match sync_type {
                    SyncType::Mutex => {
                        let mut guard = shared_clone.mtx_res.lock().unwrap();
                        if print_output {
                            do_work(c);
                        } else {
                            guard.0 = c;
                            guard.1 += 1;
                        }
                    }
                    SyncType::Semaphore => {
                        shared_clone.sem_res.acquire();
                        do_work(c);
                        shared_clone.sem_res.release();
                    }
                    SyncType::SpinLock => {
                        shared_clone.spin_res.lock();
                        do_work(c);
                        shared_clone.spin_res.unlock();
                    }
                    SyncType::SpinWait => {
                        let mut sw = SpinWait::new();
                        loop {
                            if let Ok(mut guard) = shared_clone.mtx_res.try_lock() {
                                if print_output {
                                    do_work(c);
                                } else {
                                    guard.0 = c;
                                    guard.1 += 1;
                                }
                                break;
                            }
                            sw.spin_once();
                        }
                    }
                    SyncType::Monitor => {
                        shared_clone.mon_res.enter();
                        do_work(c);
                        shared_clone.mon_res.exit();
                    }
                }
            }

            if print_output {
                if shared_clone
                    .winner_id
                    .compare_exchange(-1, i as i64, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok()
                {
                    let _lock = shared_clone.mtx_winner.lock().unwrap();
                    println!("\n[Финиш] Победитель – поток #{}", i);
                }
            }
        }));
    }

    for h in handles {
        h.join().unwrap();
    }

    start_time.elapsed().as_micros() as i64
}
