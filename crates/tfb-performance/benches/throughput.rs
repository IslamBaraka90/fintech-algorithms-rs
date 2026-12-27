//! Standalone CPU benchmark. Run with cargo bench --bench throughput.
use std::hint::black_box;
use std::time::Instant;
use tfb_performance::*;

fn measure<T>(name: &str, iterations: u32, mut run: impl FnMut() -> T) {
    for _ in 0..100 {
        black_box(run());
    }
    let start = Instant::now();
    for _ in 0..iterations {
        black_box(run());
    }
    println!(
        "{name} ({iterations} calls): {:?} per call",
        start.elapsed() / iterations
    );
}
fn main() {
    let r = ReturnInput::new(100., 105.);
    let xs = vec![0.0001; 1024];
    let h = ReturnInput::holding(100., xs.clone());
    measure("simple", 100000, || simple_return(black_box(&r)).unwrap());
    measure("compound 1024", 5000, || {
        holding_period_return(black_box(&h)).unwrap()
    });
    measure("volatility 1024", 5000, || {
        sample_volatility(black_box(&xs), 252.).unwrap()
    });
    measure("drawdown 1024", 5000, || {
        drawdown_path(black_box(&xs)).unwrap()
    });
}
