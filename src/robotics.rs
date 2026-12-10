use core::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};

#[derive(Debug, Clone, Copy, Default)]
pub struct RtStats {
    pub ticks: u64,
    pub target_us: u64,
    pub min_jitter_us: i64,
    pub max_jitter_us: i64,
    pub avg_jitter_us: i64,
    pub overruns: u64,
    pub infer_ops: u64,
    pub loop_us_min: u64,
    pub loop_us_avg: u64,
    pub loop_us_max: u64,
}

static RUNNING: AtomicBool = AtomicBool::new(false);
static SAFE_STOP: AtomicBool = AtomicBool::new(false);
static MODE: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0); // 0=sim,1=uart,2=ipc
static DURATION_MS: AtomicU64 = AtomicU64::new(0);
static LAST_HEARTBEAT_MS: AtomicU64 = AtomicU64::new(0);

static ST_TICKS: AtomicU64 = AtomicU64::new(0);
static ST_TARGET_US: AtomicU64 = AtomicU64::new(0);
static ST_MIN_JITTER: AtomicI64 = AtomicI64::new(i64::MAX);
static ST_MAX_JITTER: AtomicI64 = AtomicI64::new(i64::MIN);
static ST_AVG_JITTER: AtomicI64 = AtomicI64::new(0);
static ST_OVERRUNS: AtomicU64 = AtomicU64::new(0);
static ST_INFER_OPS: AtomicU64 = AtomicU64::new(0);
static ST_LOOP_MIN: AtomicU64 = AtomicU64::new(u64::MAX);
static ST_LOOP_AVG: AtomicU64 = AtomicU64::new(0);
static ST_LOOP_MAX: AtomicU64 = AtomicU64::new(0);
static LAST_SENSOR: AtomicU64 = AtomicU64::new(0);
static LAST_ACTUATOR: AtomicU64 = AtomicU64::new(0);

fn i64_abs(v: i64) -> i64 { if v < 0 { -v } else { v } }

// Tiny int8 model (loaded from FS or builtin)
fn tiny_infer(sensor: i32, setpoint: i32) -> i32 {
    crate::ml::infer(sensor, setpoint)
}

pub fn start_background(duration_ms: u64, use_uart_sensor: bool) -> bool {
    let mode = if use_uart_sensor { 1 } else { 0 };
    start_background_mode(duration_ms, mode)
}

pub fn start_background_mode(duration_ms: u64, mode: u8) -> bool {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return false;
    }
    SAFE_STOP.store(false, Ordering::SeqCst);
    MODE.store(mode, Ordering::SeqCst);
    DURATION_MS.store(duration_ms, Ordering::SeqCst);
    ST_TICKS.store(0, Ordering::Relaxed);
    ST_OVERRUNS.store(0, Ordering::Relaxed);
    ST_INFER_OPS.store(0, Ordering::Relaxed);
    ST_MIN_JITTER.store(i64::MAX, Ordering::Relaxed);
    ST_MAX_JITTER.store(i64::MIN, Ordering::Relaxed);
    ST_AVG_JITTER.store(0, Ordering::Relaxed);
    ST_LOOP_MIN.store(u64::MAX, Ordering::Relaxed);
    ST_LOOP_AVG.store(0, Ordering::Relaxed);
    ST_LOOP_MAX.store(0, Ordering::Relaxed);
    LAST_SENSOR.store(0, Ordering::Relaxed);
    LAST_ACTUATOR.store(0, Ordering::Relaxed);
    LAST_HEARTBEAT_MS.store(crate::interrupts::uptime_ms(), Ordering::Relaxed);
    true
}

pub fn stop_background() { RUNNING.store(false, Ordering::SeqCst); }
pub fn is_running() -> bool { RUNNING.load(Ordering::Relaxed) }
pub fn is_safe_stop() -> bool { SAFE_STOP.load(Ordering::Relaxed) }
pub fn heartbeat_age_ms() -> u64 {
    crate::interrupts::uptime_ms().saturating_sub(LAST_HEARTBEAT_MS.load(Ordering::Relaxed))
}
pub fn last_sensor() -> u64 { LAST_SENSOR.load(Ordering::Relaxed) }
pub fn last_actuator() -> u64 { LAST_ACTUATOR.load(Ordering::Relaxed) }
pub fn mode() -> u8 { MODE.load(Ordering::Relaxed) }

pub fn snapshot() -> RtStats {
    let ticks = ST_TICKS.load(Ordering::Relaxed);
    RtStats {
        ticks,
        target_us: ST_TARGET_US.load(Ordering::Relaxed),
        min_jitter_us: {
            let v = ST_MIN_JITTER.load(Ordering::Relaxed); if v == i64::MAX { 0 } else { v }
        },
        max_jitter_us: {
            let v = ST_MAX_JITTER.load(Ordering::Relaxed); if v == i64::MIN { 0 } else { v }
        },
        avg_jitter_us: ST_AVG_JITTER.load(Ordering::Relaxed),
        overruns: ST_OVERRUNS.load(Ordering::Relaxed),
        infer_ops: ST_INFER_OPS.load(Ordering::Relaxed),
        loop_us_min: {
            let v = ST_LOOP_MIN.load(Ordering::Relaxed); if v == u64::MAX { 0 } else { v }
        },
        loop_us_avg: ST_LOOP_AVG.load(Ordering::Relaxed),
        loop_us_max: ST_LOOP_MAX.load(Ordering::Relaxed),
    }
}

fn publish(stats: &RtStats) {
    ST_TICKS.store(stats.ticks, Ordering::Relaxed);
    ST_TARGET_US.store(stats.target_us, Ordering::Relaxed);
    ST_MIN_JITTER.store(stats.min_jitter_us, Ordering::Relaxed);
    ST_MAX_JITTER.store(stats.max_jitter_us, Ordering::Relaxed);
    ST_AVG_JITTER.store(stats.avg_jitter_us, Ordering::Relaxed);
    ST_OVERRUNS.store(stats.overruns, Ordering::Relaxed);
    ST_INFER_OPS.store(stats.infer_ops, Ordering::Relaxed);
    ST_LOOP_MIN.store(stats.loop_us_min, Ordering::Relaxed);
    ST_LOOP_AVG.store(stats.loop_us_avg, Ordering::Relaxed);
    ST_LOOP_MAX.store(stats.loop_us_max, Ordering::Relaxed);
    LAST_HEARTBEAT_MS.store(crate::interrupts::uptime_ms(), Ordering::Relaxed);
}

pub fn run_control_demo(duration_ms: u64) -> RtStats { run_control_demo_opts(duration_ms, false) }

pub fn run_control_demo_opts(duration_ms: u64, use_uart_sensor: bool) -> RtStats {
    run_control_demo_mode(duration_ms, if use_uart_sensor { 1 } else { 0 })
}

pub fn run_control_demo_mode(duration_ms: u64, mode: u8) -> RtStats {
    let hz = crate::interrupts::TIMER_HZ.load(Ordering::Relaxed).max(1);
    let target_us: u64 = 1_000_000 / hz;
    let total_ticks = (duration_ms.saturating_mul(hz)) / 1000;
    let mut stats = RtStats {
        ticks: 0, target_us,
        min_jitter_us: i64::MAX, max_jitter_us: i64::MIN, avg_jitter_us: 0,
        overruns: 0, infer_ops: 0,
        loop_us_min: u64::MAX, loop_us_avg: 0, loop_us_max: 0,
    };
    if total_ticks == 0 { stats.min_jitter_us = 0; stats.max_jitter_us = 0; stats.loop_us_min = 0; return stats; }

    let setpoint: i32 = 100;
    let mut sensor: i32 = 0;
    let mut integral: i32 = 0;
    let mut prev_err: i32 = 0;
    let start_tick = crate::interrupts::ticks();
    let mut last_tick = start_tick;
    let mut sum_jitter: i64 = 0;
    let mut sum_loop_us: u64 = 0;

    while crate::interrupts::ticks().wrapping_sub(start_tick) < total_ticks {
        let now = crate::interrupts::ticks();
        if now == last_tick { core::hint::spin_loop(); continue; }
        let t0 = crate::drivers::tsc::micros();
        let dt_ticks = now.wrapping_sub(last_tick);
        last_tick = now;

        let actual_us = (dt_ticks as i64) * (target_us as i64);
        let jitter = actual_us - (target_us as i64);
        if jitter < stats.min_jitter_us { stats.min_jitter_us = jitter; }
        if jitter > stats.max_jitter_us { stats.max_jitter_us = jitter; }
        if dt_ticks > 1 { stats.overruns += dt_ticks - 1; }
        sum_jitter += i64_abs(jitter);

        match mode {
            1 => { if let Some(b) = crate::drivers::uart::try_read_byte() { sensor = ((b as i32) * 200) / 255; } }
            2 => { if let Some(v) = crate::ipc::read_sensor() { sensor = (v as i32).clamp(0, 200); } }
            _ => {}
        }

        let infer = tiny_infer(sensor, setpoint);
        stats.infer_ops += 4;
        let err = setpoint - sensor;
        integral += err;
        let deriv = err - prev_err;
        prev_err = err;
        let control = (2 * err) + (integral / 32) + (deriv * 3) / 2 + infer / 8;
        let actuator = (100 + (control / 8)).clamp(0, 200) as u16;
        let _ = crate::ipc::publish_actuator(actuator);
        LAST_SENSOR.store(sensor as u64, Ordering::Relaxed);
        LAST_ACTUATOR.store(actuator as u64, Ordering::Relaxed);
        if mode == 0 { sensor += control / 16; }
        if sensor > 200 { sensor = 200; }
        if sensor < -200 { sensor = -200; }

        let loop_us = crate::drivers::tsc::micros().saturating_sub(t0);
        if loop_us < stats.loop_us_min { stats.loop_us_min = loop_us; }
        if loop_us > stats.loop_us_max { stats.loop_us_max = loop_us; }
        sum_loop_us = sum_loop_us.saturating_add(loop_us);

        stats.ticks += 1;
        if stats.ticks % 100 == 0 { publish(&stats); }
        if stats.ticks > total_ticks + 2 { break; }
    }

    if stats.ticks == 0 { stats.min_jitter_us = 0; stats.max_jitter_us = 0; stats.avg_jitter_us = 0; stats.loop_us_min = 0; }
    else { stats.avg_jitter_us = sum_jitter / (stats.ticks as i64); stats.loop_us_avg = sum_loop_us / stats.ticks; }
    if stats.min_jitter_us == i64::MAX { stats.min_jitter_us = 0; }
    if stats.max_jitter_us == i64::MIN { stats.max_jitter_us = 0; }
    if stats.loop_us_min == u64::MAX { stats.loop_us_min = 0; }
    let _ = integral;
    stats
}

pub async fn control_task() {
    loop {
        if !RUNNING.load(Ordering::Relaxed) {
            let target = crate::interrupts::uptime_ms() + 10;
            while crate::interrupts::uptime_ms() < target { crate::task::yield_now().await; }
            continue;
        }

        let ms = DURATION_MS.load(Ordering::Relaxed);
        let mode = MODE.load(Ordering::Relaxed);
        let hz = crate::interrupts::TIMER_HZ.load(Ordering::Relaxed).max(1);
        let target_us: u64 = 1_000_000 / hz;
        let total_ticks = (ms.saturating_mul(hz)) / 1000;
        let mut stats = RtStats {
            ticks: 0, target_us,
            min_jitter_us: i64::MAX, max_jitter_us: i64::MIN, avg_jitter_us: 0,
            overruns: 0, infer_ops: 0,
            loop_us_min: u64::MAX, loop_us_avg: 0, loop_us_max: 0,
        };
        let setpoint: i32 = 100;
        let mut sensor: i32 = 0;
        let mut integral: i32 = 0;
        let mut prev_err: i32 = 0;
        let start_tick = crate::interrupts::ticks();
        let mut last_tick = start_tick;
        let mut sum_jitter: i64 = 0;
        let mut sum_loop_us: u64 = 0;

        while RUNNING.load(Ordering::Relaxed) && crate::interrupts::ticks().wrapping_sub(start_tick) < total_ticks {
            let now = crate::interrupts::ticks();
            if now == last_tick { crate::task::yield_now().await; continue; }
            let t0 = crate::drivers::tsc::micros();
            let dt_ticks = now.wrapping_sub(last_tick);
            last_tick = now;

            let actual_us = (dt_ticks as i64) * (target_us as i64);
            let jitter = actual_us - (target_us as i64);
            if jitter < stats.min_jitter_us { stats.min_jitter_us = jitter; }
            if jitter > stats.max_jitter_us { stats.max_jitter_us = jitter; }
            if dt_ticks > 1 { stats.overruns += dt_ticks - 1; }
            sum_jitter += i64_abs(jitter);

            match mode {
                1 => { if let Some(b) = crate::drivers::uart::try_read_byte() { sensor = ((b as i32) * 200) / 255; } }
                2 => { if let Some(v) = crate::ipc::read_sensor() { sensor = (v as i32).clamp(0, 200); } }
                _ => {}
            }
            let infer = tiny_infer(sensor, setpoint);
            stats.infer_ops += 4;
            let err = setpoint - sensor;
            integral += err;
            let deriv = err - prev_err;
            prev_err = err;
            let control = (2 * err) + (integral / 32) + (deriv * 3) / 2 + infer / 8;
            let actuator = (100 + (control / 8)).clamp(0, 200) as u16;
            let _ = crate::ipc::publish_actuator(actuator);
            LAST_SENSOR.store(sensor as u64, Ordering::Relaxed);
            LAST_ACTUATOR.store(actuator as u64, Ordering::Relaxed);
            if mode == 0 { sensor += control / 16; }
            if sensor > 200 { sensor = 200; }
            if sensor < -200 { sensor = -200; }

            let loop_us = crate::drivers::tsc::micros().saturating_sub(t0);
            if loop_us < stats.loop_us_min { stats.loop_us_min = loop_us; }
            if loop_us > stats.loop_us_max { stats.loop_us_max = loop_us; }
            sum_loop_us = sum_loop_us.saturating_add(loop_us);
            stats.ticks += 1;
            if stats.ticks % 100 == 0 { publish(&stats); }
            if stats.overruns > (stats.ticks / 10).max(5) {
                SAFE_STOP.store(true, Ordering::SeqCst);
                crate::serial_println!("[RT][WATCHDOG] SAFE_STOP overruns={} ticks={}", stats.overruns, stats.ticks);
                RUNNING.store(false, Ordering::SeqCst);
                break;
            }
            crate::task::yield_now().await;
        }

        if stats.ticks == 0 { stats.min_jitter_us = 0; stats.max_jitter_us = 0; stats.avg_jitter_us = 0; stats.loop_us_min = 0; }
        else { stats.avg_jitter_us = sum_jitter / (stats.ticks as i64); stats.loop_us_avg = sum_loop_us / stats.ticks; }
        if stats.min_jitter_us == i64::MAX { stats.min_jitter_us = 0; }
        if stats.max_jitter_us == i64::MIN { stats.max_jitter_us = 0; }
        if stats.loop_us_min == u64::MAX { stats.loop_us_min = 0; }
        let _ = integral;
        publish(&stats);
        RUNNING.store(false, Ordering::SeqCst);
    }
}
