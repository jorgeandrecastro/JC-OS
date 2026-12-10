use core::sync::atomic::{AtomicUsize, Ordering};
use spin::Mutex;
use x86_64::instructions::port::Port;

const COM1: u16 = 0x3F8;
const RX_BUF: usize = 256;

static RX_HEAD: AtomicUsize = AtomicUsize::new(0);
static RX_TAIL: AtomicUsize = AtomicUsize::new(0);
static RX: Mutex<[u8; RX_BUF]> = Mutex::new([0; RX_BUF]);
static RX_OVERRUNS: AtomicUsize = AtomicUsize::new(0);

pub fn init() {
    unsafe {
        let mut ier: Port<u8> = Port::new(COM1 + 1);
        let mut fcr: Port<u8> = Port::new(COM1 + 2);
        let mut lcr: Port<u8> = Port::new(COM1 + 3);
        let mut mcr: Port<u8> = Port::new(COM1 + 4);
        // 8N1 (already mostly set by uart_16550 init), enable FIFO
        lcr.write(0x03);
        fcr.write(0xC7); // enable+clear FIFO, 14-byte threshold
        mcr.write(0x0B); // OUT2, RTS, DTR
        ier.write(0x01); // RX available interrupt
    }
    crate::serial_println!("[UART] COM1 RX IRQ enabled (ring buffer {})", RX_BUF);
}

fn push_byte(b: u8) {
    let head = RX_HEAD.load(Ordering::Relaxed);
    let next = (head + 1) % RX_BUF;
    let tail = RX_TAIL.load(Ordering::Acquire);
    if next == tail {
        RX_OVERRUNS.fetch_add(1, Ordering::Relaxed);
        return;
    }
    {
        let mut buf = RX.lock();
        buf[head] = b;
    }
    RX_HEAD.store(next, Ordering::Release);
}

pub fn on_irq() {
    unsafe {
        let mut lsr: Port<u8> = Port::new(COM1 + 5);
        let mut data: Port<u8> = Port::new(COM1 + 0);
        // drain while data ready
        for _ in 0..16 {
            let st = lsr.read();
            if st & 0x01 == 0 { break; }
            let b = data.read();
            push_byte(b);
        }
    }
}

pub fn try_read_byte() -> Option<u8> {
    let tail = RX_TAIL.load(Ordering::Relaxed);
    let head = RX_HEAD.load(Ordering::Acquire);
    if tail == head { return None; }
    let b = {
        let buf = RX.lock();
        buf[tail]
    };
    RX_TAIL.store((tail + 1) % RX_BUF, Ordering::Release);
    Some(b)
}

pub fn overruns() -> usize { RX_OVERRUNS.load(Ordering::Relaxed) }
pub fn buffered_len() -> usize {
    let head = RX_HEAD.load(Ordering::Acquire);
    let tail = RX_TAIL.load(Ordering::Relaxed);
    if head >= tail { head - tail } else { RX_BUF - tail + head }
}
