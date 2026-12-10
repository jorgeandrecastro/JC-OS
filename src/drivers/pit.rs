use x86_64::instructions::port::Port;

const PIT_CH0: u16 = 0x40;
const PIT_CMD: u16 = 0x43;
const PIT_HZ: u32 = 1_193_182;

pub fn init(hz: u32) {
    let divisor = (PIT_HZ / hz.max(1)).clamp(1, 65535) as u16;
    unsafe {
        let mut cmd: Port<u8> = Port::new(PIT_CMD);
        let mut data: Port<u8> = Port::new(PIT_CH0);
        cmd.write(0x36); // ch0, lobyte/hibyte, mode 3
        data.write((divisor & 0xFF) as u8);
        data.write((divisor >> 8) as u8);
    }
    crate::serial_println!("[PIT] {} Hz (divisor {})", hz, divisor);
}
