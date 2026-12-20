//! Phase 0 check of Burn on CUDA (issue #3).
//!
//! Trains the toy BiLSTM tagger on the CUDA backend, saves the weights as
//! safetensors, loads them on the CPU backend (Flex) and checks that CPU
//! inference matches the GPU. Prints training speed and peak GPU memory.
//!
//! ```sh
//! cargo run --release -p addrs-neural --features cuda --example cuda_check -- --out <dir>
//! ```
//!
//! Writes `<dir>/tagger.safetensors` and `<dir>/report.md`. Exits non-zero if
//! CPU and GPU disagree beyond the tolerance.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use addrs_neural::store;
use addrs_neural::toy::{ToyBatch, ToyConfig};
use addrs_neural::train::{TrainConfig, train};
use addrs_neural::{Tagger, TaggerConfig};
use burn::prelude::*;

/// A CPU score `c` and a GPU score `g` agree when
/// `|g - c| <= ABS_TOLERANCE + REL_TOLERANCE * |c|`.
///
/// On tensor-core GPUs Burn's matmuls round f32 inputs to TF32 (10-bit
/// mantissa, unit roundoff 2^-11 ≈ 4.9e-4), and Burn 0.22 has no switch to
/// turn this off. The CPU computes in full f32. The tolerance is about ten
/// TF32 rounding units, allowing for error carried through the 32-step
/// recurrence.
const ABS_TOLERANCE: f32 = 5e-3;
const REL_TOLERANCE: f32 = 5e-3;
/// Seed for the held-out comparison batch (distinct from training batches).
const EVAL_SEED: u64 = 0x0e7a1;

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<bool, String> {
    let args = parse_args()?;
    let out = &args.out;
    std::fs::create_dir_all(out).map_err(|e| format!("creating {}: {e}", out.display()))?;

    let toy = ToyConfig::new();
    let model_config = toy.tagger_config();
    let config = TrainConfig {
        batch_size: args.batch_size,
        ..TrainConfig::default()
    };
    let train_device = if args.train_on_cpu {
        Device::flex()
    } else {
        Device::cuda(0)
    };

    let sampler = NvidiaSmiSampler::start();
    let (model, report) =
        train(&toy, &model_config, &config, &train_device).map_err(|e| e.to_string())?;
    let smi_peak_mib = sampler.stop();

    let eval = toy.batch(256, config.seq_len, EVAL_SEED);
    let train_scores = scores(&model, &eval, &train_device)?;

    let weights = out.join("tagger.safetensors");
    store::save_file(&model, &weights).map_err(|e| e.to_string())?;
    let cpu = Device::flex();
    let cpu_model = store::load_file(&model_config, &weights, &cpu).map_err(|e| e.to_string())?;
    let cpu_scores = scores(&cpu_model, &eval, &cpu)?;

    let comparison = compare(&train_scores, &cpu_scores, &eval.labels, toy.num_labels());
    let passed = comparison.worst_tolerance_ratio <= 1.0 && comparison.tag_mismatches == 0;

    let text = render(
        &train_device,
        &model_config,
        &config,
        &report,
        smi_peak_mib,
        &comparison,
        passed,
    );
    print!("{text}");
    let report_path = out.join("report.md");
    std::fs::write(&report_path, &text)
        .map_err(|e| format!("writing {}: {e}", report_path.display()))?;
    println!(
        "\nWrote {} and {}",
        weights.display(),
        report_path.display()
    );
    Ok(passed)
}

struct Args {
    out: PathBuf,
    batch_size: usize,
    train_on_cpu: bool,
}

const USAGE: &str = "usage: cuda_check --out <dir> [--batch-size <n>] [--train-on cuda|cpu]";

fn parse_args() -> Result<Args, String> {
    let mut out = None;
    let mut batch_size = TrainConfig::default().batch_size;
    let mut train_on_cpu = false;
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next().ok_or(USAGE)?;
        match flag.as_str() {
            "--out" => out = Some(PathBuf::from(value)),
            "--batch-size" => batch_size = value.parse().map_err(|_| USAGE)?,
            "--train-on" => {
                train_on_cpu = match value.as_str() {
                    "cuda" => false,
                    "cpu" => true,
                    _ => return Err(USAGE.to_owned()),
                }
            }
            _ => return Err(USAGE.to_owned()),
        }
    }
    Ok(Args {
        out: out.ok_or(USAGE)?,
        batch_size,
        train_on_cpu,
    })
}

/// Label scores for `batch`, flattened row-major.
fn scores(model: &Tagger, batch: &ToyBatch, device: &Device) -> Result<Vec<f32>, String> {
    model
        .forward(batch.tokens(device))
        .into_data()
        .try_to_vec::<f32>()
        .map_err(|e| format!("reading scores: {e:?}"))
}

struct Comparison {
    tokens: usize,
    max_abs_diff: f32,
    max_abs_score: f32,
    /// Largest `|g - c| / (ABS_TOLERANCE + REL_TOLERANCE * |c|)`; at most 1
    /// when every score is within tolerance.
    worst_tolerance_ratio: f32,
    tag_mismatches: usize,
    gpu_accuracy: f64,
    cpu_accuracy: f64,
}

fn compare(gpu: &[f32], cpu: &[f32], labels: &[u32], num_labels: usize) -> Comparison {
    let max_abs_diff = gpu
        .iter()
        .zip(cpu)
        .map(|(g, c)| (g - c).abs())
        .fold(0.0, f32::max);
    let max_abs_score = cpu.iter().map(|c| c.abs()).fold(0.0, f32::max);
    let worst_tolerance_ratio = gpu
        .iter()
        .zip(cpu)
        .map(|(g, c)| (g - c).abs() / (ABS_TOLERANCE + REL_TOLERANCE * c.abs()))
        .fold(0.0, f32::max);
    let gpu_tags = argmax(gpu, num_labels);
    let cpu_tags = argmax(cpu, num_labels);
    let accuracy = |tags: &[u32]| {
        let right = tags.iter().zip(labels).filter(|(t, l)| t == l).count();
        right as f64 / labels.len() as f64
    };
    Comparison {
        tokens: labels.len(),
        max_abs_diff,
        max_abs_score,
        worst_tolerance_ratio,
        tag_mismatches: gpu_tags
            .iter()
            .zip(&cpu_tags)
            .filter(|(g, c)| g != c)
            .count(),
        gpu_accuracy: accuracy(&gpu_tags),
        cpu_accuracy: accuracy(&cpu_tags),
    }
}

fn argmax(scores: &[f32], num_labels: usize) -> Vec<u32> {
    scores
        .chunks_exact(num_labels)
        .map(|row| {
            let mut best = 0;
            for (i, &s) in row.iter().enumerate() {
                if s > row[best] {
                    best = i;
                }
            }
            best as u32
        })
        .collect()
}

fn render(
    train_device: &Device,
    model: &TaggerConfig,
    config: &TrainConfig,
    report: &addrs_neural::train::TrainReport,
    smi_peak_mib: Option<u64>,
    cmp: &Comparison,
    passed: bool,
) -> String {
    let mib = |b: Option<u64>| {
        b.map_or("n/a".to_owned(), |b| {
            format!("{:.1} MiB", b as f64 / 1_048_576.0)
        })
    };
    let mut s = String::new();
    let _ = writeln!(s, "# Burn CUDA check\n");
    let _ = writeln!(s, "Trained on: {train_device:?}");
    let _ = writeln!(
        s,
        "Model: BiLSTM tagger, vocab {}, embed {}, hidden {} per direction, {} labels",
        model.vocab_size, model.d_embed, model.d_hidden, model.num_labels
    );
    let _ = writeln!(
        s,
        "Training: {} epochs × {} steps, batch {} × {} tokens, Adam lr {}, seed {}\n",
        config.epochs,
        config.steps_per_epoch,
        config.batch_size,
        config.seq_len,
        config.learning_rate,
        config.seed
    );
    let _ = writeln!(s, "| Measure | Value |\n| --- | --- |");
    let losses: Vec<String> = report
        .epoch_losses
        .iter()
        .map(|l| format!("{l:.4}"))
        .collect();
    let _ = writeln!(s, "| Loss at end of each epoch | {} |", losses.join(", "));
    let _ = writeln!(
        s,
        "| Training speed | {:.1} steps/s ({} steps after {} warm-up, {:.2} s) |",
        report.steps_per_second(),
        report.timed_steps,
        config.warmup_steps,
        report.timed_seconds
    );
    let _ = writeln!(
        s,
        "| Peak GPU memory, Burn allocator | {} reserved |",
        mib(report.peak_bytes_reserved)
    );
    let _ = writeln!(
        s,
        "| Peak GPU memory, nvidia-smi (whole process) | {} |",
        smi_peak_mib.map_or("n/a".to_owned(), |m| format!("{m} MiB"))
    );
    let _ = writeln!(
        s,
        "| Held-out accuracy, trained device / CPU | {:.4} / {:.4} ({} tokens) |",
        cmp.gpu_accuracy, cmp.cpu_accuracy, cmp.tokens
    );
    let _ = writeln!(
        s,
        "| Largest score difference, trained device vs CPU | {:.3e} (largest score {:.2}) |",
        cmp.max_abs_diff, cmp.max_abs_score
    );
    let _ = writeln!(
        s,
        "| Worst difference / tolerance ({ABS_TOLERANCE:.0e} + {REL_TOLERANCE:.0e} × \\|score\\|) | {:.3} (pass: ≤ 1) |",
        cmp.worst_tolerance_ratio
    );
    let _ = writeln!(s, "| Tokens tagged differently | {} |", cmp.tag_mismatches);
    let _ = writeln!(s, "\nResult: {}", if passed { "PASS" } else { "FAIL" });
    s
}

/// Polls `nvidia-smi` for this process's GPU memory and keeps the maximum.
struct NvidiaSmiSampler {
    stop: Arc<AtomicBool>,
    handle: thread::JoinHandle<Option<u64>>,
}

impl NvidiaSmiSampler {
    fn start() -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let pid = std::process::id().to_string();
        let handle = thread::spawn(move || {
            let mut peak = None;
            while !flag.load(Ordering::Relaxed) {
                peak = peak.max(sample_mib(&pid));
                thread::sleep(Duration::from_millis(100));
            }
            peak.max(sample_mib(&pid))
        });
        Self { stop, handle }
    }

    fn stop(self) -> Option<u64> {
        self.stop.store(true, Ordering::Relaxed);
        self.handle.join().ok().flatten()
    }
}

fn sample_mib(pid: &str) -> Option<u64> {
    let output = Command::new("nvidia-smi")
        .args([
            "--query-compute-apps=pid,used_memory",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(|line| {
            let (p, mib) = line.split_once(',')?;
            (p.trim() == pid).then(|| mib.trim().parse().ok()).flatten()
        })
}
