//! Clipped GOP drawing. Only the kernel knows the physical video address.
use bootloader_api::{FrameBufferInfo, ImageInfo, PixelFormat};
use core::sync::atomic::{AtomicU64, Ordering};
use spin::Once;
static VIEW: AtomicU64 = AtomicU64::new(0);
static SCREEN: Once<FrameBufferInfo> = Once::new();
static CLIP_ORIGIN: AtomicU64 = AtomicU64::new(0);
static CLIP_END: AtomicU64 = AtomicU64::new(0);
static WALLPAPERS: Once<[ImageInfo; 2]> = Once::new();
pub fn init(info: FrameBufferInfo, wallpapers: [ImageInfo; 2]) {
    SCREEN.call_once(|| info);
    WALLPAPERS.call_once(|| wallpapers);
    let image = wallpapers[0];
    crate::serial_println!(
        "[graphics] wallpaper source: {}x{}",
        image.width,
        image.height
    );
}
pub fn framebuffer_base() -> Option<u64> {
    SCREEN.get().map(|f| f.address)
}

/// Describe only a framebuffer whose geometry and storage cover every scanline.
pub fn display_info() -> Option<crate::driver::DisplayInfo> {
    let f = SCREEN.get()?;
    let bytes = f.stride.checked_mul(f.height)?.checked_mul(4)?;
    if f.width == 0
        || f.height == 0
        || f.stride < f.width
        || bytes > f.byte_len
        || f.address == 0
        || f.back_buffer == 0
        || f.address == f.back_buffer
        || f.address % 4 != 0
        || f.back_buffer % 4 != 0
    {
        return None;
    }
    Some(crate::driver::DisplayInfo {
        width: f.width,
        height: f.height,
        stride: f.stride,
        bits_per_pixel: 32,
        pixel_format: f.pixel_format,
        back_buffered: true,
        desktop_scaling: true,
        hardware_acceleration: false,
        hardware_mode_switching: false,
    })
}
fn native() -> &'static FrameBufferInfo {
    SCREEN.get().unwrap()
}
fn screen() -> FrameBufferInfo {
    let mut f = *native();
    let view = VIEW.load(Ordering::Relaxed);
    if view != 0 {
        f.width = (view >> 32) as usize;
        f.height = view as u32 as usize;
    }
    f
}
pub fn reset_view() {
    VIEW.store(0, Ordering::Relaxed);
    CLIP_END.store(0, Ordering::Relaxed);
}
pub fn native_size() -> u64 {
    (native().width as u64) << 32 | native().height as u64
}
pub fn configure(resolution: u64, zoom: u64) -> bool {
    let (w, h) = position(resolution);
    let f = native();
    if !(600..=f.width).contains(&w)
        || !(480..=f.height).contains(&h)
        || !matches!(zoom, 100 | 125 | 150 | 200)
    {
        return false;
    }
    let (w, h) = (w * 100 / zoom as usize, h * 100 / zoom as usize);
    if w < 600 || h < 480 {
        return false;
    }
    VIEW.store((w as u64) << 32 | h as u64, Ordering::Relaxed);
    set_clip(0, 0);
    damage(0, 0, f.width, f.height);
    crate::serial_println!(
        "[display] desktop {}x{}, zoom {}%, canvas {}x{}",
        resolution >> 32,
        resolution as u32,
        zoom,
        w,
        h
    );
    true
}
pub fn pointer_position(x: usize, y: usize) -> (usize, usize) {
    let f = screen();
    let n = native();
    (x * f.width / n.width, y * f.height / n.height)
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
fn physical_rect(origin: u64, extent: u64) -> (usize, usize, usize, usize) {
    let (x, y) = position(origin);
    let (w, h) = position(extent);
    let f = screen();
    let n = native();
    let left = x.min(f.width) * n.width / f.width;
    let top = y.min(f.height) * n.height / f.height;
    let right = x.saturating_add(w).min(f.width) * n.width / f.width;
    let bottom = y.saturating_add(h).min(f.height) * n.height / f.height;
    (
        left,
        top,
        right.saturating_sub(left),
        bottom.saturating_sub(top),
    )
}

pub fn set_clip(origin: u64, extent: u64) {
    if extent == 0 {
        CLIP_END.store(0, Ordering::Relaxed);
        return;
    }
    let (x, y, w, h) = physical_rect(origin, extent);
    CLIP_ORIGIN.store((x as u64) << 32 | y as u64, Ordering::Relaxed);
    CLIP_END.store(((x + w) as u64) << 32 | (y + h) as u64, Ordering::Relaxed);
}

fn clip() -> Region {
    let end = CLIP_END.load(Ordering::Relaxed);
    if end == 0 {
        return Region {
            left: 0,
            top: 0,
            right: native().width,
            bottom: native().height,
        };
    }
    let (left, top) = position(CLIP_ORIGIN.load(Ordering::Relaxed));
    let (right, bottom) = position(end);
    Region {
        left,
        top,
        right,
        bottom,
    }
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
    let f = native();
    let c = clip();
    let right = x.saturating_add(w).min(c.right);
    let bottom = y.saturating_add(h).min(c.bottom);
    let x = x.max(c.left);
    let y = y.max(c.top);
    let w = right.saturating_sub(x);
    let h = bottom.saturating_sub(y);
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
            && cursor.x < right + HOTSPOT_X
            && cursor.y < bottom + HOTSPOT_Y;
    }
    if repaint {
        cursor.paint(true);
    }
}
fn address(x: usize, y: usize) -> *mut u32 {
    let f = native();
    (f.back_buffer as *mut u32).wrapping_add(y * f.stride + x)
}
fn display(x: usize, y: usize) -> *mut u32 {
    let f = native();
    (f.address as *mut u32).wrapping_add(y * f.stride + x)
}
pub fn rect(origin: u64, extent: u64, color: u32, radius: usize) {
    let logical = screen();
    let f = native();
    let (x, y, w, h) = physical_rect(origin, extent);
    if w == 0 || h == 0 {
        return;
    }
    let c = clip();
    let r = (radius * f.width / logical.width).min(w / 2).min(h / 2);
    let value = pixel(color);
    for py in y.max(c.top)..(y + h).min(c.bottom) {
        let row = py - y;
        let dy = r.saturating_sub(row.min(h - 1 - row) + 1);
        let inset = if dy == 0 {
            0
        } else {
            r - (r * r - dy * dy).isqrt()
        };
        let left = (x + inset).max(c.left);
        let right = (x + w - inset).min(c.right);
        if left < right {
            unsafe {
                core::slice::from_raw_parts_mut(address(left, py), right - left).fill(value);
            }
        }
    }
    damage(x, y, w, h);
}

pub fn shadow(origin: u64, extent: u64) {
    let (x, y, w, h) = physical_rect(origin, extent);
    if w == 0 || h == 0 {
        return;
    }
    let c = clip();
    let radius = (6 * native().width / screen().width).max(1);
    let left = x.saturating_sub(radius).max(c.left);
    let top = y.saturating_sub(radius).max(c.top);
    let right = (x + w + radius).min(c.right);
    let bottom = (y + h + radius).min(c.bottom);
    for py in top..bottom {
        for px in left..right {
            if px >= x && px < x + w && py >= y && py < y + h {
                continue;
            }
            let dx = x.saturating_sub(px).max(px.saturating_sub(x + w - 1));
            let dy = y.saturating_sub(py).max(py.saturating_sub(y + h - 1));
            let distance = (dx * dx + dy * dy).isqrt();
            if distance > radius {
                continue;
            }
            let alpha = ((radius - distance + 1).pow(2) * 40 / (radius + 1).pow(2)) as u8;
            unsafe {
                let p = address(px, py);
                p.write(crate::font::blend(p.read(), 0, alpha));
            }
        }
    }
    damage(
        left,
        top,
        right.saturating_sub(left),
        bottom.saturating_sub(top),
    );
}

pub fn text(origin: u64, s: &str, color: u32, style: usize) {
    use crate::font::{MONO, TITLE, UI};
    let (base, scale, family) = match style & 0x1ff {
        0x101 => (&UI, 1, 1),
        0x102 => (&TITLE, 1, 2),
        2 => (&MONO, 2, 0),
        3 => (&MONO, 3, 0),
        _ => (&MONO, 1, 0),
    };
    let (mut x, y) = position(origin);
    let f = screen();
    let n = native();
    let c = clip();
    if style & 0x200 != 0 {
        let width: usize = s.bytes().map(|b| base.glyph(b).0 * scale).sum();
        x = x.saturating_sub(width / 2);
    }
    let ink = pixel(color);
    let target_h = (base.height * scale * n.height / f.height).max(1);
    let raster = crate::font::raster_font(family, target_h);
    let top = y.min(f.height) * n.height / f.height;
    let bottom = y.saturating_add(base.height * scale).min(f.height) * n.height / f.height;
    let left = x.min(f.width) * n.width / f.width;
    for byte in s.bytes() {
        let advance = base.glyph(byte).0 * scale;
        if x.saturating_add(advance) > f.width {
            break;
        }
        let dx = x * n.width / f.width;
        let dw = ((x + base.width * scale) * n.width / f.width)
            .saturating_sub(dx)
            .max(1);
        let dh = bottom.saturating_sub(top).max(1);
        if byte != b' ' {
            let (_, mask) = raster.glyph(byte);
            for py in top.max(c.top)..bottom.min(c.bottom) {
                let sy = (((py - top) * 2 + 1) * raster.height * 128 / dh)
                    .saturating_sub(128)
                    .min((raster.height - 1) * 256);
                let y0 = sy / 256;
                let y1 = (y0 + 1).min(raster.height - 1);
                let fy = sy % 256;
                for px in dx.max(c.left)..(dx + dw).min(c.right) {
                    let sx = (((px - dx) * 2 + 1) * raster.width * 128 / dw)
                        .saturating_sub(128)
                        .min((raster.width - 1) * 256);
                    let x0 = sx / 256;
                    let x1 = (x0 + 1).min(raster.width - 1);
                    let fx = sx % 256;
                    let a = mask[y0 * raster.width + x0] as usize * (256 - fx)
                        + mask[y0 * raster.width + x1] as usize * fx;
                    let b = mask[y1 * raster.width + x0] as usize * (256 - fx)
                        + mask[y1 * raster.width + x1] as usize * fx;
                    let coverage = ((a * (256 - fy) + b * fy + 32768) >> 16) as u8;
                    if coverage != 0 {
                        unsafe {
                            let p = address(px, py);
                            p.write(crate::font::blend(p.read(), ink, coverage));
                        }
                    }
                }
            }
        }
        x += advance;
    }
    let right = x.saturating_add(base.width * scale).min(f.width) * n.width / f.width;
    damage(
        left,
        top,
        right.saturating_sub(left),
        bottom.saturating_sub(top),
    );
}

pub fn wallpaper(dark: bool, origin: u64, extent: u64) {
    let image = WALLPAPERS.get().unwrap()[dark as usize];
    let (data, width, height): (&[u8], usize, usize) = if image.address != 0 {
        (
            unsafe {
                core::slice::from_raw_parts(
                    image.address as *const u8,
                    image.width * image.height * 3,
                )
            },
            image.width,
            image.height,
        )
    } else {
        (
            if dark {
                include_bytes!(concat!(env!("OUT_DIR"), "/dark.rgb"))
            } else {
                include_bytes!(concat!(env!("OUT_DIR"), "/light.rgb"))
            },
            960,
            540,
        )
    };
    let f = native();
    let c = clip();
    let crop_w = width.min(height * f.width / f.height);
    let crop_h = height.min(width * f.height / f.width);
    let (x0, y0, w, h) = if extent == 0 {
        (0, 0, f.width, f.height)
    } else {
        physical_rect(origin, extent)
    };
    damage(x0, y0, w, h);
    let read = |x: usize, y: usize| {
        let i = (y * width + x) * 3;
        u32::from_be_bytes([0, data[i], data[i + 1], data[i + 2]])
    };
    for y in y0.max(c.top)..y0.saturating_add(h).min(c.bottom) {
        let sy =
            ((height - crop_h) / 2 * 256 + y * crop_h * 256 / f.height).min((height - 1) * 256);
        let y1 = (sy / 256 + 1).min(height - 1);
        for x in x0.max(c.left)..x0.saturating_add(w).min(c.right) {
            let sx =
                ((width - crop_w) / 2 * 256 + x * crop_w * 256 / f.width).min((width - 1) * 256);
            let x1 = (sx / 256 + 1).min(width - 1);
            let top = crate::font::blend(read(sx / 256, sy / 256), read(x1, sy / 256), sx as u8);
            let bottom = crate::font::blend(read(sx / 256, y1), read(x1, y1), sx as u8);
            let rgb = crate::font::blend(top, bottom, sy as u8);
            unsafe {
                address(x, y).write(pixel(rgb));
            }
        }
    }
}

const SIDE: usize = 30;
const HOTSPOT_X: usize = 9;
const HOTSPOT_Y: usize = 3;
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
        let f = native();
        self.x = self.x.saturating_add_signed(dx as isize).min(f.width - 1);
        self.y = self.y.saturating_add_signed(dy as isize).min(f.height - 1);
        self.paint(true);
    }

    fn paint(&mut self, show: bool) {
        let f = native();
        for (i, rgba) in SPRITE.chunks_exact(4).enumerate() {
            // The arrow tip is inset in the transparent icon.
            let x = (self.x + i % SIDE).wrapping_sub(HOTSPOT_X);
            let y = (self.y + i / SIDE).wrapping_sub(HOTSPOT_Y);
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
