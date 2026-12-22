//! Clipped GOP drawing. Only the kernel knows the physical video address.
use bootloader_api::{FrameBufferInfo, PixelFormat};
use spin::Once;
static SCREEN: Once<FrameBufferInfo> = Once::new();
pub fn init(info: FrameBufferInfo) {
    SCREEN.call_once(|| info);
}
fn screen() -> &'static FrameBufferInfo {
    SCREEN.get().unwrap()
}
pub fn size() -> u64 {
    let f = screen();
    (f.width as u64) << 32 | f.height as u64
}
fn pixel(rgb: u32) -> u32 {
    match screen().pixel_format {
        PixelFormat::Bgr => rgb & 0xffffff,
        PixelFormat::Rgb => rgb.swap_bytes() >> 8,
    }
}
fn position(pair: u64) -> (usize, usize) {
    ((pair >> 32) as usize, pair as u32 as usize)
}
fn address(x: usize, y: usize) -> *mut u32 {
    let f = screen();
    (f.address as *mut u32).wrapping_add(y * f.stride + x)
}
pub fn rect(origin: u64, extent: u64, color: u32, radius: usize) {
    let (x, y) = position(origin);
    let (w, h) = position(extent);
    let f = screen();
    if x >= f.width || y >= f.height {
        return;
    }
    let r = radius.min(w / 2).min(h / 2);
    let value = pixel(color);
    for row in 0..h.min(f.height - y) {
        let dy = r.saturating_sub(row.min(h - 1 - row) + 1);
        let inset = r - (r * r - dy * dy).isqrt();
        let count = (w - 2 * inset).min(f.width.saturating_sub(x + inset));
        if count > 0 {
            // The clipped span is entirely within this framebuffer row.
            unsafe {
                core::arch::asm!("rep stosd", inout("rdi") address(x+inset,y+row)=>_, inout("rcx") count=>_,in("eax") value,options(nostack));
            }
        }
    }
}
pub fn text(origin: u64, s: &str, color: u32, scale: usize) {
    let (mut x, y) = position(origin);
    let f = screen();
    let value = pixel(color);
    for b in s.bytes() {
        if x + 8 * scale > f.width || y + 16 * scale > f.height {
            break;
        }
        for j in 0..16 * scale {
            let bits = crate::vga_font::VGA_FONT_8X16[b as usize * 16 + j / scale];
            for i in 0..8 * scale {
                if bits & (128 >> (i / scale)) != 0 {
                    unsafe {
                        address(x + i, y + j).write_volatile(value);
                    }
                }
            }
        }
        x += 8 * scale;
    }
}

pub struct Cursor {
    pub x: usize,
    pub y: usize,
    saved: [u32; 16 * 20],
    visible: bool,
}
impl Cursor {
    pub const fn new() -> Self {
        Self {
            x: 40,
            y: 60,
            saved: [0; 320],
            visible: false,
        }
    }
    pub fn hide(&mut self) {
        if !self.visible {
            return;
        }
        for i in 0..320 {
            unsafe {
                address(self.x + i % 16, self.y + i / 16).write_volatile(self.saved[i]);
            }
        }
        self.visible = false;
    }
    pub fn show(&mut self, dx: i32, dy: i32) {
        let f = screen();
        self.x = (self.x as i32 + dx).clamp(0, f.width as i32 - 16) as usize;
        self.y = (self.y as i32 + dy).clamp(0, f.height as i32 - 20) as usize;
        for i in 0..320 {
            let (x, y) = (i % 16, i / 16);
            let p = address(self.x + x, self.y + y);
            self.saved[i] = unsafe { p.read_volatile() };
            if (y <= 14 && x <= y) || (y > 12 && x <= y - 6 && x + 1 >= y - 9) {
                let edge = x == 0
                    || x == y
                    || y == 14
                    || y == 19
                    || (y > 14 && (x == y - 6 || x + 1 == y - 9));
                unsafe {
                    p.write_volatile(if edge { 0x141329 } else { 0xffffff });
                }
            }
        }
        self.visible = true;
    }
}
