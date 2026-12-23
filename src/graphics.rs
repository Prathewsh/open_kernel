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
// Keep distant updates (e.g. clock, window and taskbar) separate. Merge
// intersecting rectangles and bound storage even for fragmented frames.
#[derive(Clone, Copy)]
struct Region {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
}

static DAMAGE: spin::Mutex<[Option<Region>; 8]> = spin::Mutex::new([None; 8]);

fn damage(x: usize, y: usize, w: usize, h: usize) {
    let f = screen();
    if x >= f.width || y >= f.height || w == 0 || h == 0 {
        return;
    }
    let mut r = Region {
        left: x,
        top: y,
        right: (x + w).min(f.width),
        bottom: (y + h).min(f.height),
    };
    let mut regions = DAMAGE.lock();
    let mut empty = None;
    for (i, slot) in regions.iter_mut().enumerate() {
        let Some(other) = *slot else {
            empty = Some(i);
            continue;
        };
        if r.left > other.right
            || r.right < other.left
            || r.top > other.bottom
            || r.bottom < other.top
        {
            continue;
        }
        r.left = r.left.min(other.left);
        r.top = r.top.min(other.top);
        r.right = r.right.max(other.right);
        r.bottom = r.bottom.max(other.bottom);
        *slot = None;
        empty = Some(i);
    }
    if let Some(i) = empty {
        regions[i] = Some(r);
    } else {
        regions.fill(None);
        regions[0] = Some(Region {
            left: 0,
            top: 0,
            right: f.width,
            bottom: f.height,
        });
    }
}

pub fn present(cursor: &mut Cursor) {
    let regions = core::mem::take(&mut *DAMAGE.lock());
    let mut repaint = false;
    for Region {
        left,
        top,
        right,
        bottom,
    } in regions.into_iter().flatten()
    {
        for y in top..bottom {
            // Only aligned 64-bit stores to the device. Handle edge pixels
            // individually when a dirty span starts or ends on an odd pixel.
            unsafe {
                let mut src = address(left, y);
                let mut dst = display(left, y);
                let mut count = right - left;
                if dst as usize & 7 != 0 {
                    dst.write_volatile(src.read());
                    src = src.add(1);
                    dst = dst.add(1);
                    count -= 1;
                }
                for i in 0..count / 2 {
                    dst.cast::<u64>()
                        .add(i)
                        .write_volatile(src.cast::<u64>().add(i).read_unaligned());
                }
                if count % 2 == 1 {
                    dst.add(count - 1).write_volatile(src.add(count - 1).read());
                }
            }
        }
        repaint |= cursor.x + SIDE > left
            && cursor.y + SIDE > top
            && cursor.x < right + 11
            && cursor.y < bottom + 4;
    }
    if repaint {
        cursor.paint(true);
    }
}
fn address(x: usize, y: usize) -> *mut u32 {
    let f = screen();
    (f.back_buffer as *mut u32).wrapping_add(y * f.stride + x)
}
fn display(x: usize, y: usize) -> *mut u32 {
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
    damage(x, y, w, h);
    let r = radius.min(w / 2).min(h / 2);
    let value = pixel(color);
    for row in 0..h.min(f.height - y) {
        let dy = r.saturating_sub(row.min(h - 1 - row) + 1);
        let inset = if dy == 0 {
            0
        } else {
            r - (r * r - dy * dy).isqrt()
        };
        let count = (w - 2 * inset).min(f.width.saturating_sub(x + inset));
        if count > 0 {
            // The clipped span is entirely within this framebuffer row.
            unsafe {
                core::slice::from_raw_parts_mut(address(x + inset, y + row), count).fill(value);
            }
        }
    }
}
pub fn text(origin: u64, s: &str, color: u32, style: usize) {
    use crate::font::{MONO, TITLE, UI};
    let centered = style & 0x200 != 0;
    match style & 0x1ff {
        0x101 => draw_text::<1>(&UI, origin, s, color, centered),
        0x102 => draw_text::<1>(&TITLE, origin, s, color, centered),
        2 => draw_text::<2>(&MONO, origin, s, color, centered),
        3 => draw_text::<3>(&MONO, origin, s, color, centered),
        _ => draw_text::<1>(&MONO, origin, s, color, centered),
    }
}

// Specialize by scale so native-size glyphs need no per-pixel division.
fn draw_text<const SCALE: usize>(
    font: &crate::font::Font,
    origin: u64,
    s: &str,
    color: u32,
    centered: bool,
) {
    use crate::font::blend;
    let (mut x, y) = position(origin);
    let f = screen();
    let scale = SCALE;
    let height = font.height * scale;
    if y + height > f.height {
        return;
    }
    if centered {
        let width: usize = s.bytes().map(|b| font.glyph(b).0 * scale).sum();
        x = x.saturating_sub(width / 2);
    }
    let left = x;
    let ink = pixel(color);
    for byte in s.bytes() {
        let (advance, mask) = font.glyph(byte);
        if x + advance * scale > f.width {
            break;
        }
        if byte != b' ' {
            let width = (font.width * scale).min(f.width - x);
            for row in 0..height {
                let dst = address(x, y + row);
                let offset = (row / scale) * font.width;
                for col in 0..width {
                    let a = mask[offset + col / scale];
                    if a != 0 {
                        // Both the row and the right edge are clipped above.
                        unsafe {
                            let p = dst.add(col);
                            p.write(if a == 255 {
                                ink
                            } else {
                                blend(p.read(), ink, a)
                            });
                        }
                    }
                }
            }
        }
        x += advance * scale;
    }
    damage(left, y, x - left + font.width * scale, height);
}

pub fn wallpaper(dark: bool, origin: u64, extent: u64) {
    const W: usize = 960;
    const H: usize = 540;
    let data: &[u8; W * H * 3] = if dark {
        include_bytes!(concat!(env!("OUT_DIR"), "/dark.rgb"))
    } else {
        include_bytes!(concat!(env!("OUT_DIR"), "/light.rgb"))
    };
    let f = screen();
    // Center-crop to fill the display without stretching.
    let width = W.min(H * f.width / f.height);
    let height = H.min(W * f.height / f.width);
    let (x0, y0) = position(origin);
    let (w, h) = if extent == 0 {
        (f.width, f.height)
    } else {
        position(extent)
    };
    damage(x0, y0, w, h);
    let rgb_order = f.pixel_format == PixelFormat::Rgb;
    // At Full HD each source pixel maps to a 2x2 block. Decode it once.
    if f.width == 2 * W && f.height == 2 * H && (x0 | y0 | w | h) & 1 == 0 {
        for y in (y0..(y0 + h).min(f.height)).step_by(2) {
            let mut i = (y / 2 * W + x0 / 2) * 3;
            for x in (x0..(x0 + w).min(f.width)).step_by(2) {
                let rgb = u32::from_be_bytes([0, data[i], data[i + 1], data[i + 2]]);
                let color = if rgb_order {
                    rgb.swap_bytes() >> 8
                } else {
                    rgb
                };
                let pair = color as u64 * 0x1_0000_0001;
                unsafe {
                    address(x, y).cast::<u64>().write_unaligned(pair);
                    address(x, y + 1).cast::<u64>().write_unaligned(pair);
                }
                i += 3;
            }
        }
        return;
    }
    for y in y0..(y0 + h).min(f.height) {
        let row = (H - height) / 2 + y * height / f.height;
        for x in x0..(x0 + w).min(f.width) {
            let col = (W - width) / 2 + x * width / f.width;
            let i = (row * W + col) * 3;
            let rgb = u32::from_be_bytes([0, data[i], data[i + 1], data[i + 2]]);
            unsafe {
                address(x, y).write(if rgb_order {
                    rgb.swap_bytes() >> 8
                } else {
                    rgb
                })
            };
        }
    }
}

const SIDE: usize = 38;
const SPRITE: &[u8; SIDE * SIDE * 4] = include_bytes!(concat!(env!("OUT_DIR"), "/cursor.rgba"));

pub struct Cursor {
    pub x: usize,
    pub y: usize,
    visible: bool,
}
impl Cursor {
    pub const fn new() -> Self {
        Self {
            x: 40,
            y: 60,
            visible: false,
        }
    }

    pub fn hide(&mut self) {
        if self.visible {
            self.paint(false);
        }
    }

    pub fn show(&mut self, dx: i32, dy: i32) {
        let f = screen();
        self.x = self.x.saturating_add_signed(dx as isize).min(f.width - 1);
        self.y = self.y.saturating_add_signed(dy as isize).min(f.height - 1);
        self.paint(true);
    }

    fn paint(&mut self, show: bool) {
        let f = screen();
        for (i, rgba) in SPRITE.chunks_exact(4).enumerate() {
            // The arrow tip is inset in the transparent icon.
            let x = (self.x + i % SIDE).wrapping_sub(11);
            let y = (self.y + i / SIDE).wrapping_sub(4);
            if rgba[3] == 0 || x >= f.width || y >= f.height {
                continue;
            }
            let p = display(x, y);
            let bg = unsafe { address(x, y).read() };
            if show {
                let mut value = pixel(u32::from_be_bytes([0, rgba[0], rgba[1], rgba[2]]));
                for shift in [0, 8, 16] {
                    let channel = (bg >> shift) & 255;
                    value += ((channel * (255 - rgba[3] as u32) + 127) / 255) << shift;
                }
                unsafe { p.write_volatile(value) };
            } else {
                unsafe { p.write_volatile(bg) };
            }
        }
        self.visible = show;
    }
}
