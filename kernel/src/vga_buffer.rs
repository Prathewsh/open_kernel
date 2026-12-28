use bootloader_api::{FrameBufferInfo, PixelFormat};
use core::fmt;
use spin::Mutex;

use crate::font::{blend, MONO};

const GLYPH_WIDTH: usize = 8;
const GLYPH_HEIGHT: usize = 16;

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    Black,
    Green,
    LightGreen,
    White,
    Amber,
    Cyan,
    Magenta,
    Red,
}

impl Color {
    const fn rgb(self) -> (u8, u8, u8) {
        match self {
            Self::Black => (0, 0, 0),
            Self::Green => (0, 170, 0),
            Self::LightGreen => (85, 255, 85),
            Self::White => (255, 255, 255),
            Self::Amber => (255, 170, 0),
            Self::Cyan => (0, 255, 255),
            Self::Magenta => (255, 0, 255),
            Self::Red => (255, 85, 85),
        }
    }
}

pub struct Writer {
    framebuffer: Option<FrameBufferInfo>,
    column: usize,
    row: usize,
    foreground: Color,
    background: Color,
}

impl Writer {
    const fn new() -> Self {
        Self {
            framebuffer: None,
            column: 0,
            row: 0,
            foreground: Color::White,
            background: Color::Black,
        }
    }

    fn init(&mut self, framebuffer: FrameBufferInfo) {
        assert!(
            framebuffer.address != 0,
            "bootloader provided no framebuffer"
        );
        assert!(
            framebuffer.byte_len >= framebuffer.stride * framebuffer.height * 4,
            "framebuffer is smaller than its mode information"
        );
        self.framebuffer = Some(framebuffer);
        self.clear_screen();
    }

    fn dimensions(&self) -> (usize, usize) {
        let framebuffer = self.framebuffer.expect("framebuffer not initialized");
        (
            framebuffer.width / GLYPH_WIDTH,
            framebuffer.height / GLYPH_HEIGHT,
        )
    }

    pub fn write_byte(&mut self, byte: u8) {
        match byte {
            b'\n' => self.new_line(),
            0x08 => self.backspace(),
            byte => {
                let (columns, rows) = self.dimensions();
                if self.column >= columns {
                    self.new_line();
                }
                if self.row >= rows {
                    self.scroll();
                }

                self.draw_glyph(byte, self.column * GLYPH_WIDTH, self.row * GLYPH_HEIGHT);
                self.column += 1;
            }
        }
    }

    pub fn clear_screen(&mut self) {
        self.fill_from(0);
        self.column = 0;
        self.row = 0;
    }

    fn backspace(&mut self) {
        if self.column == 0 {
            return;
        }
        self.column -= 1;
        self.draw_glyph(b' ', self.column * GLYPH_WIDTH, self.row * GLYPH_HEIGHT);
    }

    fn new_line(&mut self) {
        self.column = 0;
        self.row += 1;
        let (_, rows) = self.dimensions();
        if self.row >= rows {
            self.scroll();
        }
    }

    fn fill_from(&self, row: usize) {
        let f = self.framebuffer.expect("framebuffer not initialized");
        let (r, g, b) = self.background.rgb();
        let value = match f.pixel_format {
            PixelFormat::Rgb => u32::from_le_bytes([r, g, b, 0]),
            PixelFormat::Bgr => u32::from_le_bytes([b, g, r, 0]),
        };
        // The stride includes padding. init checks that every row fits.
        unsafe {
            core::arch::asm!("rep stosd",
                inout("rdi") (f.address as *mut u32).add(row * f.stride) => _,
                inout("rcx") (f.height - row) * f.stride => _,
                in("eax") value, options(nostack));
        }
    }

    fn scroll(&mut self) {
        let f = self.framebuffer.expect("framebuffer not initialized");
        self.row = f.height / GLYPH_HEIGHT - 1;
        let retained = self.row * GLYPH_HEIGHT;
        // Copy forward because the destination starts below the source in memory.
        unsafe {
            core::arch::asm!("rep movsd",
                inout("rsi") (f.address as *const u32).add(GLYPH_HEIGHT * f.stride) => _,
                inout("rdi") f.address => _,
                inout("rcx") retained * f.stride => _, options(nostack));
        }
        self.fill_from(retained);
    }

    fn draw_glyph(&mut self, byte: u8, x: usize, y: usize) {
        let f = self.framebuffer.expect("framebuffer not initialized");
        if x + GLYPH_WIDTH > f.width || y + GLYPH_HEIGHT > f.height {
            return;
        }
        let pack = |(r, g, b)| match f.pixel_format {
            PixelFormat::Rgb => u32::from_le_bytes([r, g, b, 0]),
            PixelFormat::Bgr => u32::from_le_bytes([b, g, r, 0]),
        };
        let fg = pack(self.foreground.rgb());
        let bg = pack(self.background.rgb());
        let (_, mask) = MONO.glyph(byte);
        for (row, values) in mask.chunks_exact(GLYPH_WIDTH).enumerate() {
            let offset = (y + row) * f.stride + x;
            for (col, &alpha) in values.iter().enumerate() {
                unsafe {
                    (f.address as *mut u32)
                        .add(offset + col)
                        .write_volatile(blend(bg, fg, alpha));
                }
            }
        }
    }

    pub fn write_string(&mut self, text: &str) {
        for byte in text.bytes() {
            match byte {
                0x20..=0x7e | b'\n' | 0x08 => self.write_byte(byte),
                _ => self.write_byte(0xfe),
            }
        }
    }
}

static WRITER: Mutex<Writer> = Mutex::new(Writer::new());

pub fn init(framebuffer: FrameBufferInfo) {
    x86_64::instructions::interrupts::without_interrupts(|| {
        WRITER.lock().init(framebuffer);
    });
}

pub fn clear_screen() {
    x86_64::instructions::interrupts::without_interrupts(|| {
        WRITER.lock().clear_screen();
    });
}

pub fn set_colors(foreground: Color, background: Color) {
    x86_64::instructions::interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        writer.foreground = foreground;
        writer.background = background;
    });
}

impl fmt::Write for Writer {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.write_string(text);
        Ok(())
    }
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

#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    if crate::shell::terminal::capture(args) {
        return;
    }
    use core::fmt::Write;
    x86_64::instructions::interrupts::without_interrupts(|| {
        WRITER.lock().write_fmt(args).unwrap();
    });
}
