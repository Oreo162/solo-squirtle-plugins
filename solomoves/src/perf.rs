//! Test-only frame timing probe. Off unless sd:/ultimate/solo_perf.txt exists.
//! While solo Squirtle uses Shell Smash, and for 120 frames after (the fragments),
//! it writes each slow frame (over 25 ms) and a summary per use to sd:/ultimate/solo_diag.log.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

static ON: AtomicBool = AtomicBool::new(false);
static mut LAST: [Option<Instant>; 8] = [None; 8];
static mut WATCHING: [bool; 8] = [false; 8];
static mut WAS_IN_MOVE: [bool; 8] = [false; 8];
static mut FRAME: [u32; 8] = [0; 8];
static mut AFTER: [u32; 8] = [0; 8];
static mut USES: [u32; 8] = [0; 8];
static mut WORST: [u128; 8] = [0; 8];
static mut SLOW: [u32; 8] = [0; 8];

const AFTER_FRAMES: u32 = 120;
const SLOW_MS: u128 = 25;

pub fn init() {
    if std::path::Path::new("sd:/ultimate/solo_perf.txt").exists() {
        ON.store(true, Ordering::Relaxed);
        crate::log_raw("perf probe on");
    }
}

pub unsafe fn frame(e: usize, in_move: bool) {
    if !ON.load(Ordering::Relaxed) || e > 7 {
        return;
    }
    let now = Instant::now();
    let dt = LAST[e].map(|t| now.duration_since(t).as_millis()).unwrap_or(0);
    LAST[e] = Some(now);

    if in_move && !WAS_IN_MOVE[e] {
        WATCHING[e] = true;
        USES[e] += 1;
        FRAME[e] = 0;
        AFTER[e] = 0;
        WORST[e] = 0;
        SLOW[e] = 0;
    }
    WAS_IN_MOVE[e] = in_move;
    if !WATCHING[e] {
        return;
    }
    FRAME[e] += 1;
    // The first frame's gap is from before the move, so it isn't counted.
    if FRAME[e] > 1 && dt > SLOW_MS {
        SLOW[e] += 1;
        WORST[e] = WORST[e].max(dt);
        crate::log_raw(&format!("perf use={} frame={} gap={}ms in_move={}", USES[e], FRAME[e], dt, in_move));
    }
    if !in_move {
        AFTER[e] += 1;
        if AFTER[e] >= AFTER_FRAMES {
            WATCHING[e] = false;
            crate::log_raw(&format!(
                "perf use={} done: {} frames, {} slow, worst {}ms",
                USES[e], FRAME[e], SLOW[e], WORST[e]
            ));
        }
    }
}
