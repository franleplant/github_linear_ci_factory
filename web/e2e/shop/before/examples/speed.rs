//! How long 200,000 receipts take, several times over. Prints one JSON list of milliseconds.
use shop::receipt;
use shop::refund::Order;
use std::hint::black_box;
use std::time::Instant;

fn main() {
    let mut all = Vec::new();
    for _ in 0..12 {
        let start = Instant::now();
        for n in 0..200_000 {
            black_box(receipt::lines(&Order { paid: n + 1, refunded: n / 3 }));
        }
        all.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    println!("{all:.2?}");
}
