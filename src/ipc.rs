use core::sync::atomic::{AtomicUsize, Ordering};

pub const RING_SIZE: usize = 256;

pub struct SpscRing {
    buf: [u16; RING_SIZE],
    head: AtomicUsize, // write
    tail: AtomicUsize, // read
    drops: AtomicUsize,
}

impl SpscRing {
    pub const fn new() -> Self {
        Self {
            buf: [0; RING_SIZE],
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            drops: AtomicUsize::new(0),
        }
    }

    pub fn push(&self, v: u16) -> bool {
        let head = self.head.load(Ordering::Relaxed);
        let next = (head + 1) % RING_SIZE;
        let tail = self.tail.load(Ordering::Acquire);
        if next == tail {
            self.drops.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        unsafe {
            let p = self.buf.as_ptr() as *mut u16;
            core::ptr::write_volatile(p.add(head), v);
        }
        self.head.store(next, Ordering::Release);
        true
    }

    pub fn pop(&self) -> Option<u16> {
        let tail = self.tail.load(Ordering::Relaxed);
        let head = self.head.load(Ordering::Acquire);
        if tail == head { return None; }
        let v = unsafe {
            let p = self.buf.as_ptr();
            core::ptr::read_volatile(p.add(tail))
        };
        self.tail.store((tail + 1) % RING_SIZE, Ordering::Release);
        Some(v)
    }

    pub fn len(&self) -> usize {
        let head = self.head.load(Ordering::Acquire);
        let tail = self.tail.load(Ordering::Relaxed);
        if head >= tail { head - tail } else { RING_SIZE - tail + head }
    }

    pub fn drops(&self) -> usize { self.drops.load(Ordering::Relaxed) }
    pub fn clear(&self) {
        let head = self.head.load(Ordering::Acquire);
        self.tail.store(head, Ordering::Release);
    }
}

static SENSOR_TOPIC: SpscRing = SpscRing::new();
static ACTUATOR_TOPIC: SpscRing = SpscRing::new();

pub fn publish_sensor(v: u16) -> bool { SENSOR_TOPIC.push(v) }
pub fn read_sensor() -> Option<u16> { SENSOR_TOPIC.pop() }
pub fn sensor_len() -> usize { SENSOR_TOPIC.len() }
pub fn sensor_drops() -> usize { SENSOR_TOPIC.drops() }

pub fn publish_actuator(v: u16) -> bool { ACTUATOR_TOPIC.push(v) }
pub fn read_actuator() -> Option<u16> { ACTUATOR_TOPIC.pop() }
pub fn actuator_len() -> usize { ACTUATOR_TOPIC.len() }
pub fn actuator_drops() -> usize { ACTUATOR_TOPIC.drops() }
pub fn clear_actuator() { ACTUATOR_TOPIC.clear(); }
