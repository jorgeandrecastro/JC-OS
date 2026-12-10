use x86_64::structures::idt::{InterruptDescriptorTable, InterruptStackFrame, PageFaultErrorCode};
use x86_64::registers::control::Cr2;
use lazy_static::lazy_static;
use pic8259::ChainedPics;
use spin;
use core::sync::atomic::{AtomicU64, Ordering};
use crate::drivers::keyboard;
use crate::drivers::mouse;
use crate::serial_println;

pub static TICKS: AtomicU64 = AtomicU64::new(0);
pub static TIMER_HZ: AtomicU64 = AtomicU64::new(100);

pub const PIC_1_OFFSET: u8 = 32;
pub const PIC_2_OFFSET: u8 = PIC_1_OFFSET + 8;

pub static PICS: spin::Mutex<ChainedPics> =
    spin::Mutex::new(unsafe { ChainedPics::new(PIC_1_OFFSET, PIC_2_OFFSET) });

#[derive(Debug, Clone, Copy)]
#[repr(u8)]
pub enum InterruptIndex {
    Timer    = PIC_1_OFFSET,
    Keyboard = PIC_1_OFFSET + 1,
    Com1     = PIC_1_OFFSET + 4,
    Mouse    = PIC_1_OFFSET + 12,
}

impl InterruptIndex {
    fn as_u8(self) -> u8 {
        self as u8
    }

    fn as_usize(self) -> usize {
        usize::from(self as u8)
    }
}

lazy_static! {
    static ref IDT: InterruptDescriptorTable = {
        let mut idt = InterruptDescriptorTable::new();
        
        // Exceptions critiques
        idt.breakpoint.set_handler_fn(breakpoint_handler);
        idt.invalid_opcode.set_handler_fn(invalid_opcode_handler);
        idt.general_protection_fault.set_handler_fn(gp_fault_handler);
        idt.page_fault.set_handler_fn(page_fault_handler);
        idt.double_fault.set_handler_fn(double_fault_handler);
        
        // Interruptions (PIC)
        idt[InterruptIndex::Timer.as_usize()].set_handler_fn(timer_interrupt_handler);
        idt[InterruptIndex::Keyboard.as_usize()].set_handler_fn(keyboard_interrupt_handler);
        idt[InterruptIndex::Com1.as_usize()].set_handler_fn(com1_interrupt_handler);
        idt[InterruptIndex::Mouse.as_usize()].set_handler_fn(mouse_interrupt_handler);
        
        idt
    };
}

pub fn init_idt() {
    IDT.load();
    serial_println!("[IDT] Interrupt Descriptor Table loaded with exception handlers");
}

pub fn init_pic() {
    unsafe {
        PICS.lock().initialize();
        
        // Master: Timer (IRQ0) + Keyboard (IRQ1) + cascade (IRQ2) + COM1 (IRQ4)
        // Slave: Mouse (IRQ12)
        PICS.lock().write_masks(0xE8, 0xEF);
        
        serial_println!("[PIC] Initialized - Timer, Keyboard, COM1 and Mouse enabled");
    }
}

// --- HANDLERS D'EXCEPTIONS ---

extern "x86-interrupt" fn breakpoint_handler(stack_frame: InterruptStackFrame) {
    serial_println!("[EXCEPTION] BREAKPOINT at {:#x}", stack_frame.instruction_pointer);
}

extern "x86-interrupt" fn invalid_opcode_handler(stack_frame: InterruptStackFrame) {
    serial_println!("[EXCEPTION] INVALID OPCODE at {:#x}", stack_frame.instruction_pointer);
    loop {
        x86_64::instructions::hlt();
    }
}

extern "x86-interrupt" fn gp_fault_handler(stack_frame: InterruptStackFrame, error_code: u64) {
    serial_println!("[EXCEPTION] GENERAL PROTECTION FAULT (Error Code: {:#x})", error_code);
    serial_println!("            at {:#x}", stack_frame.instruction_pointer);
    serial_println!("            SP: {:#x}", stack_frame.stack_pointer);
    loop {
        x86_64::instructions::hlt();
    }
}

extern "x86-interrupt" fn page_fault_handler(stack_frame: InterruptStackFrame, error_code: PageFaultErrorCode) {
    let faulting_addr = Cr2::read();
    
    serial_println!("[EXCEPTION] PAGE FAULT");
    serial_println!("  Faulting Address: {:#x}", faulting_addr);
    serial_println!("  Instruction: {:#x}", stack_frame.instruction_pointer);
    serial_println!("  Stack Pointer: {:#x}", stack_frame.stack_pointer);
    serial_println!("  Error Code: {:?}", error_code);
    
    loop {
        x86_64::instructions::hlt();
    }
}

extern "x86-interrupt" fn double_fault_handler(
    stack_frame: InterruptStackFrame,
    _error_code: u64,
) -> ! {
    serial_println!("\n[EXCEPTION] DOUBLE FAULT");
    serial_println!("{:#?}", stack_frame);
    loop {
        x86_64::instructions::hlt();
    }
}

pub fn ticks() -> u64 { TICKS.load(Ordering::Relaxed) }
pub fn uptime_ms() -> u64 {
    let hz = TIMER_HZ.load(Ordering::Relaxed).max(1);
    ticks().saturating_mul(1000) / hz
}

extern "x86-interrupt" fn timer_interrupt_handler(_stack_frame: InterruptStackFrame) {
    TICKS.fetch_add(1, Ordering::Relaxed);
    unsafe {
        PICS.lock().notify_end_of_interrupt(InterruptIndex::Timer.as_u8());
    }
}

extern "x86-interrupt" fn keyboard_interrupt_handler(_stack_frame: InterruptStackFrame) {
    use x86_64::instructions::port::Port;

    let mut status_port = Port::new(0x64);
    let mut data_port = Port::new(0x60);

    let status: u8 = unsafe { status_port.read() };
    if status & 0x01 != 0 && status & 0x20 == 0 {
        let scancode: u8 = unsafe { data_port.read() };
        keyboard::add_scancode(scancode);
    }

    unsafe {
        PICS.lock().notify_end_of_interrupt(InterruptIndex::Keyboard.as_u8());
    }
}

extern "x86-interrupt" fn mouse_interrupt_handler(_stack_frame: InterruptStackFrame) {
    use x86_64::instructions::port::Port;

    let mut status_port = Port::new(0x64);
    let mut data_port = Port::new(0x60);

    let status: u8 = unsafe { status_port.read() };
    if status & 0x21 == 0x21 {
        let data: u8 = unsafe { data_port.read() };
        mouse::add_mouse_data(data);
    }

    unsafe {
        PICS.lock().notify_end_of_interrupt(InterruptIndex::Mouse.as_u8());
    }
}

extern "x86-interrupt" fn com1_interrupt_handler(_stack_frame: InterruptStackFrame) {
    crate::drivers::uart::on_irq();
    unsafe {
        PICS.lock().notify_end_of_interrupt(InterruptIndex::Com1.as_u8());
    }
}