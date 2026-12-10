use core::sync::atomic::{AtomicU64, Ordering};

static TSC_HZ: AtomicU64 = AtomicU64::new(0);

#[inline]
pub fn rdtsc() -> u64 {
    unsafe { core::arch::x86_64::_rdtsc() }
}

pub fn hz() -> u64 { TSC_HZ.load(Ordering::Relaxed) }

pub fn calibrate(wait_ms: u64) -> u64 {
    let start_ticks = crate::interrupts::ticks();
    let start = rdtsc();
    let target = start_ticks + ((wait_ms * crate::interrupts::TIMER_HZ.load(Ordering::Relaxed).max(1)) / 1000).max(1);
    while crate::interrupts::ticks() < target {
        x86_64::instructions::hlt();
    }
    let end = rdtsc();
    let elapsed_ms = {
        let dt = crate::interrupts::ticks().saturating_sub(start_ticks);
        (dt * 1000) / crate::interrupts::TIMER_HZ.load(Ordering::Relaxed).max(1)
    }.max(1);
    let hz = ((end.saturating_sub(start)) as u128 * 1000u128 / elapsed_ms as u128) as u64;
    TSC_HZ.store(hz, Ordering::Relaxed);
    crate::serial_println!("[TSC] calibrated ~{} MHz ({} ms)", hz / 1_000_000, elapsed_ms);
    hz
}

pub fn nanos() -> u64 {
    let hz = hz();
    if hz == 0 { return crate::interrupts::uptime_ms().saturating_mul(1_000_000); }
    // convert cycles to ns: cycles * 1_000_000_000 / hz
    ((rdtsc() as u128) * 1_000_000_000u128 / (hz as u128)) as u64
}

pub fn micros() -> u64 { nanos() / 1000 }
