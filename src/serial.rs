use uart_16550::SerialPort;
use spin::Mutex;
use lazy_static::lazy_static;

lazy_static! {
    pub static ref SERIAL1: Mutex<SerialPort> = {
        let mut serial_port = unsafe { SerialPort::new(0x3F8) };
        serial_port.init();
        Mutex::new(serial_port)
    };
}

#[doc(hidden)]
pub fn _print(args: ::core::fmt::Arguments) {
    use core::fmt::Write;
    use x86_64::instructions::interrupts;

    interrupts::without_interrupts(|| {
        SERIAL1.lock().write_fmt(args).expect("Printing to serial failed");
    });
}

#[macro_export]
macro_rules! serial_print {
    ($($arg:tt)*) => {
        $crate::serial::_print(format_args!($($arg)*)) // <-- ENLÈVE LE POINT-VIRGULE ICI
    };
}

#[macro_export]
macro_rules! serial_println {
    () => ($crate::serial_print!("\n"));
    ($($arg:tt)*) => ($crate::serial_print!("{}\n", format_args!($($arg)*)));
}

// --- CORRECTION POUR L'IA ---

/// Lit un seul octet sur le port série (bloquant). Utilise le ring buffer IRQ.
pub fn read_byte() -> u8 {
    loop {
        if let Some(b) = crate::drivers::uart::try_read_byte() { return b; }
        // fallback poll (si IRQ pas encore active)
        use x86_64::instructions::{interrupts, port::Port};
        let polled = interrupts::without_interrupts(|| {
            let mut lsr: Port<u8> = Port::new(0x3FD);
            let mut data: Port<u8> = Port::new(0x3F8);
            unsafe { if lsr.read() & 0x01 != 0 { Some(data.read()) } else { None } }
        });
        if let Some(b) = polled { return b; }
        x86_64::instructions::hlt();
    }
}

/// Lit un octet si disponible (non bloquant). Ring buffer IRQ d'abord.
pub fn try_read_byte() -> Option<u8> {
    if let Some(b) = crate::drivers::uart::try_read_byte() { return Some(b); }
    use x86_64::instructions::{interrupts, port::Port};
    interrupts::without_interrupts(|| {
        let mut lsr: Port<u8> = Port::new(0x3FD);
        let mut data: Port<u8> = Port::new(0x3F8);
        unsafe { if lsr.read() & 0x01 != 0 { Some(data.read()) } else { None } }
    })
}

/// Lit une ligne complète en ignorant les caractères de contrôle initiaux
pub fn read_line() -> alloc::string::String {
    let mut s = alloc::string::String::new();
    loop {
        let b = read_byte();
        
        // On ignore les retours à la ligne s'ils sont au tout début (nettoyage de buffer)
        if (b == b'\n' || b == b'\r') && s.is_empty() {
            continue;
        }
        
        // Fin de la réponse
        if b == b'\n' || b == b'\r' {
            break;
        }

        // On ne garde que les caractères imprimables pour éviter les glitchs VGA
        if b >= 32 && b <= 126 {
            s.push(b as char);
        }
    }
    s
}