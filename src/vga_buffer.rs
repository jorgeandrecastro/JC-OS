use volatile::Volatile;
use core::fmt;
use spin::Mutex;
use lazy_static::lazy_static;
use x86_64::instructions::port::Port;

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Color {
    Black = 0, Blue = 1, Green = 2, Cyan = 3,
    Red = 4, Magenta = 5, Brown = 6, LightGray = 7,
    DarkGray = 8, LightBlue = 9, LightGreen = 10, LightCyan = 11,
    LightRed = 12, Pink = 13, Yellow = 14, White = 15,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct ColorCode(u8);

impl ColorCode {
    pub const fn new(foreground: Color, background: Color) -> ColorCode {
        ColorCode((background as u8) << 4 | (foreground as u8))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
struct ScreenChar {
    ascii_character: u8,
    color_code: ColorCode,
}

const BUFFER_HEIGHT: usize = 25;
const BUFFER_WIDTH: usize = 80;

#[repr(transparent)]
struct Buffer {
    chars: [[Volatile<ScreenChar>; BUFFER_WIDTH]; BUFFER_HEIGHT],
}

pub struct Writer {
    pub column_position: usize,
    pub row_position: usize,
    line_lengths: [usize; BUFFER_HEIGHT],
    pub color_code: ColorCode,
    buffer: &'static mut Buffer,
}

impl Writer {
    pub fn write_byte(&mut self, byte: u8) {
        match byte {
            b'\n' => self.new_line(),
            byte => {
                if self.column_position >= BUFFER_WIDTH {
                    self.new_line();
                }

                let row = self.row_position;
                let col = self.column_position;

                self.buffer.chars[row][col].write(ScreenChar {
                    ascii_character: byte,
                    color_code: self.color_code,
                });
                self.column_position += 1;
                self.line_lengths[self.row_position] = self.column_position;
            }
        }
        self.update_cursor(); 
    }

    /// Écrit un octet à une position précise sans modifier l'état du Writer (curseur global)
    pub fn write_byte_at(&mut self, byte: u8, row: usize, col: usize) {
        if row < BUFFER_HEIGHT && col < BUFFER_WIDTH {
            self.buffer.chars[row][col].write(ScreenChar {
                ascii_character: byte,
                color_code: self.color_code,
            });
        }
    }

    pub fn invert_cell(&mut self, row: usize, col: usize) {
        if row < BUFFER_HEIGHT && col < BUFFER_WIDTH {
            let mut ch = self.buffer.chars[row][col].read();
            let code = ch.color_code.0;
            let fg = code & 0x0F;
            let bg = (code >> 4) & 0x0F;
            ch.color_code = ColorCode((fg << 4) | bg);
            self.buffer.chars[row][col].write(ch);
        }
    }

    pub fn write_string(&mut self, s: &str) {
        for byte in s.bytes() {
            match byte {
                0x20..=0x7e | b'\n' => self.write_byte(byte),
                0x08 => self.backspace(),
                _ => self.write_byte(b' '), 
            }
        }
    }

    pub fn write_string_at(&mut self, s: &str, row: usize, col: usize) {
        let old_row = self.row_position;
        let old_col = self.column_position;
        
        self.row_position = row;
        self.column_position = col;
        self.write_string(s);
        
        self.row_position = old_row;
        self.column_position = old_col;
        self.update_cursor();
    }

    pub fn new_line(&mut self) {
        if self.row_position < BUFFER_HEIGHT - 1 {
            self.row_position += 1;
        } else {
            for row in 1..BUFFER_HEIGHT { 
                for col in 0..BUFFER_WIDTH {
                    let character = self.buffer.chars[row][col].read();
                    self.buffer.chars[row - 1][col].write(character);
                }
                self.line_lengths[row - 1] = self.line_lengths[row];
            }
            self.clear_row(BUFFER_HEIGHT - 1);
        }
        self.column_position = 0;
        self.update_cursor();
    }

    fn clear_row(&mut self, row: usize) {
        let blank = ScreenChar {
            ascii_character: b' ',
            color_code: self.color_code,
        };
        for col in 0..BUFFER_WIDTH {
            self.buffer.chars[row][col].write(blank);
        }
        self.line_lengths[row] = 0;
    }

    pub fn clear_screen(&mut self) {
        for row in 0..BUFFER_HEIGHT {
            self.clear_row(row);
        }
        self.column_position = 0;
        self.row_position = 0;
        self.update_cursor();
    }

    pub fn set_color_code(&mut self, color_code: ColorCode) {
        self.color_code = color_code;
    }

    pub fn update_cursor(&mut self) {
        let pos = self.row_position * BUFFER_WIDTH + self.column_position;
        unsafe {
            let mut addr_port = Port::new(0x3D4);
            let mut data_port = Port::new(0x3D5);
            addr_port.write(0x0F as u8);
            data_port.write((pos & 0xFF) as u8);
            addr_port.write(0x0E as u8);
            data_port.write(((pos >> 8) & 0xFF) as u8);
        }
    }

    pub fn backspace(&mut self) {
        if self.column_position > 0 {
            self.column_position -= 1;
        } else if self.row_position > 0 {
            self.row_position -= 1;
            self.column_position = self.line_lengths[self.row_position];
            if self.column_position >= BUFFER_WIDTH {
                self.column_position = BUFFER_WIDTH - 1;
            }
            if self.column_position == 0 {
                self.update_cursor();
                return;
            }
            self.column_position -= 1;
        } else {
            return;
        }

        let row = self.row_position;
        let col = self.column_position;
        self.buffer.chars[row][col].write(ScreenChar {
            ascii_character: b' ',
            color_code: self.color_code,
        });
        self.line_lengths[self.row_position] = self.column_position;
        self.update_cursor();
    }

    // --- Fonctions utilitaires d'affichage ---

    pub fn write_clock(&mut self, hours: u8, minutes: u8, seconds: u8) {
        let row = 0;
        let col = 71; 
        self.write_digit_at(hours / 10, row, col);
        self.write_digit_at(hours % 10, row, col + 1);
        self.write_byte_at(b':', row, col + 2);
        self.write_digit_at(minutes / 10, row, col + 3);
        self.write_digit_at(minutes % 10, row, col + 4);
        self.write_byte_at(b':', row, col + 5);
        self.write_digit_at(seconds / 10, row, col + 6);
        self.write_digit_at(seconds % 10, row, col + 7);
    }

    fn write_digit_at(&mut self, digit: u8, row: usize, col: usize) {
        self.write_byte_at(digit + b'0', row, col);
    }

    // --- Gestion de l'état de l'écran ---

    pub fn save_screen(&self) -> ScreenState {
        let mut data = [0u8; 4000];
        for row in 0..BUFFER_HEIGHT {
            for col in 0..BUFFER_WIDTH {
                let char = self.buffer.chars[row][col].read();
                let index = (row * BUFFER_WIDTH + col) * 2;
                data[index] = char.ascii_character;
                data[index + 1] = char.color_code.0;
            }
        }
        ScreenState { chars: data, row: self.row_position, col: self.column_position }
    }

    pub fn restore_screen(&mut self, state: &ScreenState) {
        for row in 0..BUFFER_HEIGHT {
            for col in 0..BUFFER_WIDTH {
                let index = (row * BUFFER_WIDTH + col) * 2;
                self.buffer.chars[row][col].write(ScreenChar {
                    ascii_character: state.chars[index],
                    color_code: ColorCode(state.chars[index + 1]),
                });
            }
        }
        self.row_position = state.row;
        self.column_position = state.col;
        self.update_cursor();
    }
}

// --- Implémentations Globales ---

pub struct ScreenState {
    pub chars: [u8; 4000],
    pub row: usize,
    pub col: usize,
}

impl fmt::Write for Writer {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.write_string(s);
        Ok(())
    }
}

lazy_static! {
    pub static ref WRITER: Mutex<Writer> = Mutex::new(Writer {
        column_position: 0,
        row_position: 0,
        line_lengths: [0; BUFFER_HEIGHT],
        color_code: ColorCode::new(Color::LightGreen, Color::Black),
        buffer: unsafe { &mut *(0xb8000 as *mut Buffer) },
    });
}

// --- Fonctions Publiques ---

pub fn clear_screen() {
    x86_64::instructions::interrupts::without_interrupts(|| {
        WRITER.lock().clear_screen();
    });
}

pub fn backspace() {
    x86_64::instructions::interrupts::without_interrupts(|| {
        WRITER.lock().backspace();
    });
}

#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    use core::fmt::Write;
    x86_64::instructions::interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        writer.write_fmt(args).unwrap();
    });
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => ($crate::vga_buffer::_print(format_args!($($arg)*)));
}

#[macro_export]
macro_rules! println {
    () => ($crate::print!("\n"));
    ($($arg:tt)*) => ($crate::print!("{}\n", format_args!($($arg)*)));
}