//! `--measure`: how long the gallery takes to its first frame, and how much memory it holds then.
//! The numbers hunk-review's trial wrote down (0.1–1 s, about 70 MB) are for the same 9000 lines.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use gpui::App;

static START: OnceLock<Instant> = OnceLock::new();
static ON: AtomicBool = AtomicBool::new(false);
static PAINTED: AtomicBool = AtomicBool::new(false);

pub fn start() {
    START.get_or_init(Instant::now);
}

pub fn enable() {
    ON.store(true, Ordering::Relaxed);
}

fn ms() -> f64 {
    START
        .get()
        .map_or(0.0, |t| t.elapsed().as_secs_f64() * 1000.0)
}

/// Prints a step with the time since start, when measuring.
pub fn note(what: &str) {
    if ON.load(Ordering::Relaxed) {
        println!("{:>7.1} ms  {what}", ms());
    }
}

/// The first frame is painted: print the time, wait a moment, print the memory, and quit.
pub fn painted(cx: &mut App) {
    if !ON.load(Ordering::Relaxed) || PAINTED.swap(true, Ordering::Relaxed) {
        return;
    }
    note("最初の絵を描いた");
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(Duration::from_millis(500))
            .await;
        note(&format!(
            "メモリ（RSS）{}",
            rss().unwrap_or_else(|| "不明".into())
        ));
        cx.update(|cx| cx.quit());
    })
    .detach();
}

/// The resident set size, by ps (macOS and Linux).
fn rss() -> Option<String> {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()?;
    let kib: f64 = String::from_utf8(out.stdout).ok()?.trim().parse().ok()?;
    Some(format!("{:.1} MB", kib / 1024.0))
}
