use alloc::{string::String, string::ToString, vec::Vec};
use lazy_static::lazy_static;
use spin::Mutex;

pub trait Driver: Send + Sync {
    fn name(&self) -> &str;
    fn device_type(&self) -> &str;
    fn init(&mut self) -> bool;
    fn status(&self) -> &str;
    fn matches_pci(&self, _device: &crate::pci::Device) -> bool {
        false
    }
    fn display(&self) -> Option<&dyn DisplayDriver> {
        None
    }
}

#[derive(Clone, Copy)]
pub struct DisplayInfo {
    pub width: usize,
    pub height: usize,
    pub stride: usize,
    pub bits_per_pixel: usize,
    pub pixel_format: bootloader_api::PixelFormat,
    pub back_buffered: bool,
    pub desktop_scaling: bool,
    pub hardware_acceleration: bool,
    pub hardware_mode_switching: bool,
}

pub trait BlockDevice: Driver {
    fn block_size(&self) -> usize;
    fn block_count(&self) -> usize;
    fn read_block(&self, block_id: usize, buf: &mut [u8]) -> bool;
    fn write_block(&mut self, block_id: usize, buf: &[u8]) -> bool;
}

pub trait DisplayDriver: Driver {
    fn info(&self) -> Option<DisplayInfo>;
    fn width(&self) -> usize {
        self.info().map_or(0, |info| info.width)
    }
    fn height(&self) -> usize {
        self.info().map_or(0, |info| info.height)
    }
    fn configure_desktop(&self, width: usize, height: usize, zoom: u64) -> bool;
    fn fill_rect(&self, origin: u64, extent: u64, color: u32, radius: usize);
    fn draw_text(&self, origin: u64, text: &str, color: u32, style: usize);
    fn wallpaper(&self, dark: bool, origin: u64, extent: u64);
    fn present(&self, cursor: &mut crate::graphics::Cursor);
    fn set_clip(&self, origin: u64, extent: u64);
    fn shadow(&self, origin: u64, extent: u64);
}

pub struct RamDiskDriver {
    name: String,
    blocks: Vec<Vec<u8>>,
    block_size: usize,
    status: String,
}

impl RamDiskDriver {
    pub fn new(block_count: usize, block_size: usize) -> Self {
        let mut blocks = Vec::with_capacity(block_count);
        for _ in 0..block_count {
            blocks.push(alloc::vec![0u8; block_size]);
        }
        Self {
            name: String::from("ramdisk0"),
            blocks,
            block_size,
            status: String::from("active"),
        }
    }
}

impl Driver for RamDiskDriver {
    fn name(&self) -> &str {
        &self.name
    }

    fn device_type(&self) -> &str {
        "Storage (Block Device)"
    }

    fn init(&mut self) -> bool {
        self.status = String::from("ready");
        true
    }

    fn status(&self) -> &str {
        &self.status
    }
}

impl BlockDevice for RamDiskDriver {
    fn block_size(&self) -> usize {
        self.block_size
    }

    fn block_count(&self) -> usize {
        self.blocks.len()
    }

    fn read_block(&self, block_id: usize, buf: &mut [u8]) -> bool {
        if block_id < self.blocks.len() && buf.len() >= self.block_size {
            buf[..self.block_size].copy_from_slice(&self.blocks[block_id]);
            true
        } else {
            false
        }
    }

    fn write_block(&mut self, block_id: usize, buf: &[u8]) -> bool {
        if block_id < self.blocks.len() && buf.len() >= self.block_size {
            self.blocks[block_id].copy_from_slice(&buf[..self.block_size]);
            true
        } else {
            false
        }
    }
}

pub struct FramebufferDisplayDriver {
    name: String,
    status: String,
}

impl FramebufferDisplayDriver {
    pub fn new() -> Self {
        Self {
            name: String::from("gop-graphics"),
            status: String::from("uninitialized"),
        }
    }
}

impl Driver for FramebufferDisplayDriver {
    fn name(&self) -> &str {
        &self.name
    }

    fn device_type(&self) -> &str {
        "Graphics (GOP Framebuffer)"
    }

    fn init(&mut self) -> bool {
        let ready = self.info().is_some();
        self.status = String::from(if ready { "active" } else { "unavailable" });
        ready
    }

    fn status(&self) -> &str {
        &self.status
    }
    fn matches_pci(&self, device: &crate::pci::Device) -> bool {
        device.class == 3
            && crate::graphics::framebuffer_base().is_some_and(|base| device.has_memory_base(base))
    }
    fn display(&self) -> Option<&dyn DisplayDriver> {
        Some(self)
    }
}

impl DisplayDriver for FramebufferDisplayDriver {
    fn info(&self) -> Option<DisplayInfo> {
        crate::graphics::display_info()
    }
    fn configure_desktop(&self, width: usize, height: usize, zoom: u64) -> bool {
        let Some(info) = self.info() else {
            return false;
        };
        if width > info.width || height > info.height {
            return false;
        }
        crate::graphics::configure((width as u64) << 32 | height as u64, zoom)
    }
    fn fill_rect(&self, origin: u64, extent: u64, color: u32, radius: usize) {
        crate::graphics::rect(origin, extent, color, radius);
    }
    fn draw_text(&self, origin: u64, text: &str, color: u32, style: usize) {
        crate::graphics::text(origin, text, color, style);
    }
    fn wallpaper(&self, dark: bool, origin: u64, extent: u64) {
        crate::graphics::wallpaper(dark, origin, extent);
    }
    fn set_clip(&self, origin: u64, extent: u64) {
        crate::graphics::set_clip(origin, extent);
    }
    fn shadow(&self, origin: u64, extent: u64) {
        crate::graphics::shadow(origin, extent);
    }
    fn present(&self, cursor: &mut crate::graphics::Cursor) {
        crate::graphics::present(cursor);
    }
}

struct RegisteredDriver {
    driver: alloc::boxed::Box<dyn Driver>,
    ready: bool,
}

pub struct DriverManager {
    drivers: Vec<RegisteredDriver>,
    devices: Vec<crate::pci::Device>,
    discovery_truncated: bool,
}

impl DriverManager {
    pub fn new() -> Self {
        let mut mgr = Self {
            drivers: Vec::new(),
            devices: Vec::new(),
            discovery_truncated: false,
        };
        mgr.register(alloc::boxed::Box::new(RamDiskDriver::new(128, 512)));
        mgr.register(alloc::boxed::Box::new(FramebufferDisplayDriver::new()));
        mgr
    }

    pub fn register(&mut self, driver: alloc::boxed::Box<dyn Driver>) {
        self.drivers.push(RegisteredDriver {
            driver,
            ready: false,
        });
    }

    pub fn init_all(&mut self) {
        let discovery = crate::pci::discover();
        self.devices = discovery.devices;
        self.discovery_truncated = discovery.truncated;
        crate::serial_println!(
            "[OK] PCI discovery: {} functions{}",
            self.devices.len(),
            if self.discovery_truncated {
                " (limit reached)"
            } else {
                ""
            }
        );
        for entry in &mut self.drivers {
            let driver = &mut entry.driver;
            let ready = driver.init();
            entry.ready = ready;
            crate::serial_println!(
                "[{}] driver {}: {}",
                if ready { "OK" } else { "FAIL" },
                driver.name(),
                driver.status()
            );
        }
    }

    pub fn display(&self) -> Option<&dyn DisplayDriver> {
        self.drivers
            .iter()
            .filter(|entry| entry.ready)
            .find_map(|entry| entry.driver.display())
    }

    pub fn device_driver(&self, device: &crate::pci::Device) -> Option<&str> {
        self.drivers
            .iter()
            .find(|entry| entry.ready && entry.driver.matches_pci(device))
            .map(|entry| entry.driver.name())
    }

    pub fn list_drivers(&self) -> Vec<(String, String, String)> {
        self.drivers
            .iter()
            .map(|entry| {
                let d = &entry.driver;
                (
                    d.name().to_string(),
                    d.device_type().to_string(),
                    d.status().to_string(),
                )
            })
            .collect()
    }
}

lazy_static! {
    pub static ref DRIVERS: Mutex<DriverManager> = Mutex::new(DriverManager::new());
}

pub fn print_drivers() {
    let mgr = DRIVERS.lock();
    let list = mgr.list_drivers();
    crate::serial_println!("Registered Drivers ({}):", list.len());
    crate::println!("Registered Drivers ({}):", list.len());
    for (name, dev_type, status) in list {
        let msg = alloc::format!("  {:<14} [{:<24}] Status: {}", name, dev_type, status);
        crate::serial_println!("{}", msg);
        crate::println!("{}", msg);
    }
}

pub fn init() {
    DRIVERS.lock().init_all();
}

pub fn configure_display(width: usize, height: usize, zoom: u64) -> bool {
    DRIVERS
        .lock()
        .display()
        .is_some_and(|display| display.configure_desktop(width, height, zoom))
}

pub fn print_graphics() {
    let details = DRIVERS.lock().display().and_then(|display| {
        display
            .info()
            .map(|info| (display.name().to_string(), info))
    });
    let Some((name, info)) = details else {
        crate::serial_println!("Graphics: no active display driver");
        crate::println!("Graphics: no active display driver");
        return;
    };
    let canvas = crate::graphics::size();
    let msg = alloc::format!(
        "Graphics driver: {}\nNative display: {}x{}\nDesktop canvas: {}x{}\nFormat: {}-bit {:?}, stride {} pixels\nBack buffer: {}\nDesktop scaling: {}\nHardware mode switching: {}\nHardware acceleration: {}",
        name, info.width, info.height, canvas >> 32, canvas as u32,
        info.bits_per_pixel, info.pixel_format, info.stride,
        info.back_buffered, info.desktop_scaling, info.hardware_mode_switching, info.hardware_acceleration
    );
    crate::serial_println!("{}", msg);
    crate::println!("{}", msg);
}

pub fn with_display(operation: impl FnOnce(&dyn DisplayDriver)) -> bool {
    let manager = DRIVERS.lock();
    let Some(display) = manager.display() else {
        return false;
    };
    operation(display);
    true
}

pub fn print_devices() {
    let manager = DRIVERS.lock();
    let heading = alloc::format!(
        "Detected PCI functions: {}{}",
        manager.devices.len(),
        if manager.discovery_truncated {
            " (limit reached)"
        } else {
            ""
        }
    );
    crate::serial_println!("{}", heading);
    crate::println!("{}", heading);
    for device in &manager.devices {
        let a = device.address;
        let line = alloc::format!(
            "  {:02x}:{:02x}.{} {:04x}:{:04x} {:02x}:{:02x}:{:02x} {:<10} driver: {}",
            a.bus,
            a.slot,
            a.function,
            device.vendor,
            device.device,
            device.class,
            device.subclass,
            device.interface,
            device.kind(),
            manager.device_driver(device).unwrap_or("none")
        );
        crate::serial_println!("{}", line);
        crate::println!("{}", line);
    }
}
