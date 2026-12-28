//! Read-only discovery of firmware-configured PCI functions in segment zero.
//! Configuration mechanism #1: https://wiki.osdev.org/PCI
use alloc::vec::Vec;
use x86_64::instructions::{interrupts, port::Port};

#[derive(Clone, Copy, Debug)]
pub struct Address {
    pub bus: u8,
    pub slot: u8,
    pub function: u8,
}

impl Address {
    pub fn read(self, offset: u8) -> u32 {
        if self.slot >= 32 || self.function >= 8 || offset & 3 != 0 {
            return u32::MAX;
        }
        // This kernel runs on one CPU. Do not allow an interrupt to change
        // the shared CONFIG_ADDRESS between selecting and reading a register.
        interrupts::without_interrupts(|| unsafe {
            let mut address = Port::<u32>::new(0xcf8);
            let saved = address.read();
            address.write(
                0x8000_0000
                    | (self.bus as u32) << 16
                    | (self.slot as u32) << 11
                    | (self.function as u32) << 8
                    | offset as u32,
            );
            let value = Port::<u32>::new(0xcfc).read();
            address.write(saved);
            value
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Device {
    pub address: Address,
    pub vendor: u16,
    pub device: u16,
    pub class: u8,
    pub subclass: u8,
    pub interface: u8,
    pub revision: u8,
    pub header_type: u8,
    pub interrupt_line: u8,
    pub bars: [u32; 6],
}

impl Device {
    fn probe(address: Address) -> Option<Self> {
        let id = address.read(0);
        if id as u16 == 0xffff {
            return None;
        }
        let class = address.read(8);
        let header_type = (address.read(0x0c) >> 16) as u8;
        let mut bars = [0; 6];
        let count = match header_type & 0x7f {
            0 => 6,
            1 => 2,
            _ => 0,
        };
        for (i, bar) in bars.iter_mut().take(count).enumerate() {
            *bar = address.read(0x10 + i as u8 * 4);
        }
        Some(Self {
            address,
            vendor: id as u16,
            device: (id >> 16) as u16,
            class: (class >> 24) as u8,
            subclass: (class >> 16) as u8,
            interface: (class >> 8) as u8,
            revision: class as u8,
            header_type,
            interrupt_line: address.read(0x3c) as u8,
            bars,
        })
    }

    pub fn kind(&self) -> &'static str {
        match self.class {
            0x01 => "Storage",
            0x02 => "Network",
            0x03 => "Display",
            0x04 => "Multimedia",
            0x06 => "Bridge",
            0x0c => "Serial bus",
            _ => "Other",
        }
    }

    pub fn has_memory_base(&self, base: u64) -> bool {
        if self.header_type & 0x7f != 0 || base == 0 {
            return false;
        }
        let mut i = 0;
        while i < self.bars.len() {
            let bar = self.bars[i];
            if bar & 1 == 0 && bar != 0 {
                let mut address = (bar & !15) as u64;
                if (bar >> 1) & 3 == 2 {
                    if i + 1 >= self.bars.len() {
                        return false;
                    }
                    i += 1;
                    address |= (self.bars[i] as u64) << 32;
                }
                if address == base {
                    return true;
                }
            }
            i += 1;
        }
        false
    }
}

pub struct Discovery {
    pub devices: Vec<Device>,
    pub truncated: bool,
}

pub fn discover() -> Discovery {
    // Bound heap use on machines with many devices. Scan every configured bus
    // rather than assuming one root bridge or contiguous function numbers.
    let mut result = Discovery {
        devices: Vec::new(),
        truncated: false,
    };
    for bus in 0..=255 {
        for slot in 0..32 {
            let Some(first) = Device::probe(Address {
                bus,
                slot,
                function: 0,
            }) else {
                continue;
            };
            let functions = if first.header_type & 0x80 != 0 { 8 } else { 1 };
            for function in 0..functions {
                let device = if function == 0 {
                    Some(first)
                } else {
                    Device::probe(Address {
                        bus,
                        slot,
                        function,
                    })
                };
                if let Some(device) = device {
                    if result.devices.len() == 256 {
                        result.truncated = true;
                        return result;
                    }
                    result.devices.push(device);
                }
            }
        }
    }
    result
}
