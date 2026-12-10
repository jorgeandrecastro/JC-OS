// src/drivers/mouse.rs
// [Copyright 2026 Andre - Apache 2.0]

use crate::vga_buffer;
use crossbeam_queue::ArrayQueue;
use lazy_static::lazy_static;
use spin::Mutex;
use x86_64::instructions::{interrupts, port::Port};

const DATA_PORT: u16 = 0x60;
const CMD_PORT: u16 = 0x64;

const SCREEN_W: i32 = 80;
const SCREEN_H: i32 = 25;

/// Nombre d'unités souris pour déplacer le curseur d'une cellule.
/// Les cellules VGA sont ~2x plus hautes que larges, d'où Y_DIV > X_DIV.
const X_DIV: i32 = 4;
const Y_DIV: i32 = 8;

const ACK: u8 = 0xFA;
const RESEND: u8 = 0xFE;
const SPIN_LIMIT: u32 = 100_000;

/// État des boutons de la souris.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Buttons {
    pub left: bool,
    pub right: bool,
    pub middle: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseEvent {
    pub x: usize,
    pub y: usize,
    pub button: MouseButton,
    pub pressed: bool,
}

lazy_static! {
    pub static ref MOUSE_EVENTS: ArrayQueue<MouseEvent> = ArrayQueue::new(64);
}

struct MouseState {
    phase: u8,
    packet: [u8; 3],
    /// Position en unités souris (sous-cellule) : évite de perdre les petits mouvements.
    raw_x: i32,
    raw_y: i32,
    /// Cellule où le curseur est actuellement dessiné (None = pas dessiné).
    drawn_at: Option<(usize, usize)>,
    buttons: Buttons,
}

static MOUSE_STATE: Mutex<MouseState> = Mutex::new(MouseState::new());

impl MouseState {
    const fn new() -> Self {
        Self {
            phase: 0,
            packet: [0; 3],
            raw_x: (SCREEN_W / 2) * X_DIV,
            raw_y: (SCREEN_H / 2) * Y_DIV,
            drawn_at: None,
            buttons: Buttons { left: false, right: false, middle: false },
        }
    }

    fn cell(&self) -> (usize, usize) {
        ((self.raw_x / X_DIV) as usize, (self.raw_y / Y_DIV) as usize)
    }

    /// Décode un paquet complet de 3 octets.
    fn handle_packet(&mut self) {
        let flags = self.packet[0];

        // Bits 6/7 : overflow X/Y -> paquet invalide, on l'ignore
        if flags & 0xC0 != 0 {
            return;
        }

        // Valeurs sur 9 bits : le bit de signe est dans le byte de flags
        let dx = self.packet[1] as i32 - if flags & 0x10 != 0 { 256 } else { 0 };
        let dy = self.packet[2] as i32 - if flags & 0x20 != 0 { 256 } else { 0 };

        let new_buttons = Buttons {
            left: flags & 0x01 != 0,
            right: flags & 0x02 != 0,
            middle: flags & 0x04 != 0,
        };

        // L'axe Y de la souris est inversé par rapport à l'écran
        self.raw_x = (self.raw_x + dx).clamp(0, SCREEN_W * X_DIV - 1);
        self.raw_y = (self.raw_y - dy).clamp(0, SCREEN_H * Y_DIV - 1);
        let (x, y) = self.cell();

        Self::emit_button_events(self.buttons, new_buttons, x, y);
        self.buttons = new_buttons;
        self.render();
    }

    fn emit_button_events(old: Buttons, new: Buttons, x: usize, y: usize) {
        Self::emit_button(old.left, new.left, MouseButton::Left, x, y);
        Self::emit_button(old.right, new.right, MouseButton::Right, x, y);
        Self::emit_button(old.middle, new.middle, MouseButton::Middle, x, y);
    }

    fn emit_button(old: bool, new: bool, button: MouseButton, x: usize, y: usize) {
        if old != new {
            let _ = MOUSE_EVENTS.push(MouseEvent { x, y, button, pressed: new });
        }
    }

    /// Redessine le curseur seulement si la cellule a changé.
    /// L'état n'est modifié que si le dessin a réellement eu lieu.
    fn render(&mut self) {
        let (nx, ny) = self.cell();
        if self.drawn_at == Some((nx, ny)) {
            return;
        }
        if let Some(mut writer) = vga_buffer::WRITER.try_lock() {
            if let Some((ox, oy)) = self.drawn_at {
                writer.invert_cell(oy, ox); // efface l'ancien
            }
            writer.invert_cell(ny, nx);
            self.drawn_at = Some((nx, ny));
        }
        // Lock indisponible : on réessaiera au prochain paquet, sans corrompre l'état
    }
}

// ---------------------------------------------------------------- Contrôleur PS/2

/// Attend que le contrôleur soit prêt. `read = true` : attend des données à lire,
/// `read = false` : attend que le buffer d'entrée soit vide. Retourne false au timeout.
fn wait(read: bool) -> bool {
    let mut status: Port<u8> = Port::new(CMD_PORT);
    for _ in 0..SPIN_LIMIT {
        let s = unsafe { status.read() };
        let ready = if read { s & 0x01 != 0 } else { s & 0x02 == 0 };
        if ready {
            return true;
        }
    }
    false
}

fn controller_cmd(cmd: u8) -> bool {
    if !wait(false) {
        return false;
    }
    unsafe { Port::<u8>::new(CMD_PORT).write(cmd) };
    true
}

fn read_data() -> Option<u8> {
    wait(true).then(|| unsafe { Port::<u8>::new(DATA_PORT).read() })
}

fn write_data(data: u8) -> bool {
    if !wait(false) {
        return false;
    }
    unsafe { Port::<u8>::new(DATA_PORT).write(data) };
    true
}

/// Envoie un octet à la souris et attend l'ACK (avec quelques tentatives).
fn mouse_write(data: u8) -> bool {
    for _ in 0..3 {
        if !controller_cmd(0xD4) || !write_data(data) {
            return false;
        }
        match read_data() {
            Some(ACK) => return true,
            Some(RESEND) => continue,
            _ => return false,
        }
    }
    false
}

#[derive(Debug)]
pub enum MouseError {
    Timeout,
    NoAck,
}

pub fn init() -> Result<(), MouseError> {
    // Vide le buffer de sortie pour éviter les octets parasites
    let mut status: Port<u8> = Port::new(CMD_PORT);
    for _ in 0..16 {
        if unsafe { status.read() } & 0x01 == 0 {
            break;
        }
        let _ = unsafe { Port::<u8>::new(DATA_PORT).read() };
    }

    // Active le port auxiliaire (souris)
    if !controller_cmd(0xA8) {
        return Err(MouseError::Timeout);
    }

    // Lit le Command Byte, active l'IRQ12 (bit 1) et le clock souris (bit 5 à 0)
    if !controller_cmd(0x20) {
        return Err(MouseError::Timeout);
    }
    let config = read_data().ok_or(MouseError::Timeout)?;
    let config = (config | 0x02) & !0x20;
    if !controller_cmd(0x60) || !write_data(config) {
        return Err(MouseError::Timeout);
    }

    // Paramètres par défaut puis activation du streaming
    if !mouse_write(0xF6) || !mouse_write(0xF4) {
        return Err(MouseError::NoAck);
    }

    Ok(())
}

// ---------------------------------------------------------------- API publique

/// À appeler depuis le handler d'IRQ12 avec l'octet lu sur le port 0x60.
pub fn add_mouse_data(data: u8) {
    let mut s = MOUSE_STATE.lock();

    match s.phase {
        // Le bit 3 du premier octet est toujours à 1 : sert à se resynchroniser
        0 if data & 0x08 != 0 => {
            s.packet[0] = data;
            s.phase = 1;
        }
        0 => {}
        1 => {
            s.packet[1] = data;
            s.phase = 2;
        }
        _ => {
            s.packet[2] = data;
            s.phase = 0;
            s.handle_packet();
        }
    }
}

/// Position actuelle du curseur en cellules (x, y).
pub fn position() -> (usize, usize) {
    // On coupe les interruptions pour éviter un deadlock avec l'IRQ12
    interrupts::without_interrupts(|| MOUSE_STATE.lock().cell())
}

/// État actuel des boutons.
pub fn buttons() -> Buttons {
    interrupts::without_interrupts(|| MOUSE_STATE.lock().buttons)
}

/// Prochain événement clic (press/release), s'il y en a un.
pub fn poll_event() -> Option<MouseEvent> {
    MOUSE_EVENTS.pop()
}