//! Session options vs. load and run time: ort_opts <onnxruntime lib> <model> <th|en> <styles.npz?>
use ort::session::{Session, builder::GraphOptimizationLevel};
use ort::value::Tensor;
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    ort::init_from(&a[0]).unwrap().commit();
    let en = a[2] == "en";
    let n = 120usize;
    let ids: Vec<i64> =
        (0..n).map(|i| if i == 0 || i == n - 1 { 0 } else { [43i64, 56, 61, 62, 83, 156, 54][i % 7] }).collect();
    for (name, level) in [
        ("all", GraphOptimizationLevel::Level3),
        ("basic", GraphOptimizationLevel::Level1),
        ("none", GraphOptimizationLevel::Disable),
    ] {
        for threads in [1usize, 2, 4] {
            let t = Instant::now();
            let mut s = Session::builder()
                .unwrap()
                .with_optimization_level(level)
                .unwrap()
                .with_intra_threads(threads)
                .unwrap()
                .commit_from_file(&a[1])
                .unwrap();
            let load = t.elapsed();
            let mut best = f64::MAX;
            let mut secs = 0.0;
            for _ in 0..3 {
                let t = Instant::now();
                let out = if en {
                    s.run(ort::inputs![
                        "input_ids" => Tensor::from_array(([1usize, n], ids.clone())).unwrap(),
                        "style" => Tensor::from_array(([1usize, 256], vec![0.05f32; 256])).unwrap(),
                        "speed" => Tensor::from_array(([1usize], vec![1.0f32])).unwrap(),
                    ])
                    .unwrap()
                } else {
                    s.run(ort::inputs![
                        "input_ids" => Tensor::from_array(([1usize, n], ids.clone())).unwrap(),
                        "speed" => Tensor::from_array(([1usize], vec![1.0f32])).unwrap(),
                    ])
                    .unwrap()
                };
                let (_, w) = out["waveform"].try_extract_tensor::<f32>().unwrap();
                secs = w.len() as f64 / 24000.0;
                best = best.min(t.elapsed().as_secs_f64());
            }
            println!(
                "{name:>5} threads {threads}: load {:>6.0} ms, {:.2} s of sound in {:>4.0} ms (rtf {:.3})",
                load.as_secs_f64() * 1000.0,
                secs,
                best * 1000.0,
                best / secs
            );
        }
    }
}
