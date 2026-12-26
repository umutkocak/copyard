//! Measures how long it takes to find the useful parts of texts of a few kinds.
//!
//! `cargo run --release -p copyard-core --example bench_pieces`

use std::{hint::black_box, time::Instant};

use copyard_core::pieces::pieces;

const RUNS: usize = 201;

const MESSAGE: &str = "Hi Elif, the frames for order CY-118 are ready. The balance is €1,250.00, due by \
                       15 January 2027. If the courier should come earlier, call Can on +44 20 7946 0321 \
                       or write to can@example.com.\n";
const PROSE: &str = "Merhaba, toplantı 15 Ocak 2027 saat 14:30'da başlıyor. Gelemeyenler için bir özet \
                     hazırlayacağız ve herkese göndereceğiz. The harbour was quiet that morning, and nobody \
                     expected the ferry to be on time; it rarely was in winter.\n";
const CODE: &str = "    let total = rows.iter().map(|row| row.price * 1.19).sum::<f64>();\n    \
                    if total > 1_000.0 && !self.seen.contains(&row.id) { self.push(0x7F, \"a@b\", 12); }\n";
const TABLE: &str = "North\t41,200\t47,950\t2026-11-03\t0.42\nSouth\t38,700\t44,100\t2026-11-04\t0.38\n";
const LOG: &str = "2026-12-26 01:12:56.113 INFO 10.0.0.12:8443 GET /api/items/48213 200 13ms id=7f3a9c21\n";

fn main() {
    println!("median of {RUNS} runs\n");
    let kinds = [("message", MESSAGE), ("prose", PROSE), ("code", CODE), ("table", TABLE), ("log", LOG)];
    for (name, text) in kinds {
        for size in [200, 2_000, 20_000, 1_000_000] {
            let long: String = text.chars().cycle().take(size).collect();
            let mut times: Vec<f64> = (0..RUNS)
                .map(|_| {
                    let start = Instant::now();
                    black_box(pieces(black_box(&long)));
                    start.elapsed().as_secs_f64() * 1000.
                })
                .collect();
            times.sort_unstable_by(f64::total_cmp);
            println!("{name:<8}{size:>10} characters{:>9.3} ms", times[RUNS / 2]);
        }
    }
}
