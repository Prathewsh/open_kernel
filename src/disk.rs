//! Flat volume on the primary IDE slave. Sector zero identifies our format.
//! Each of the next 32 sectors contains one complete file, including its name.
use alloc::string::String;
use x86_64::instructions::port::Port;

const MAGIC: &[u8] = b"OPENKERNEL-DISK1";
const COUNT: usize = 32;
const HEADER: usize = 36;
type Sector = [u8; 512];

fn wait(data: bool) -> Result<(), ()> {
    let mut status = Port::<u8>::new(0x1f7);
    for _ in 0..100_000 {
        let value = unsafe { status.read() };
        if value == 0 || value == 0xff {
            return Err(());
        }
        if value & 0x80 == 0 {
            if value & 0x21 != 0 {
                return Err(());
            }
            if (value & 8 != 0) == data {
                return Ok(());
            }
        }
        core::hint::spin_loop();
    }
    Err(())
}

fn delay() {
    for _ in 0..4 {
        unsafe {
            Port::<u8>::new(0x3f6).read();
        }
    }
}

// Single cooperative caller, polling PIO. Never address the boot drive.
fn transfer(lba: u8, sector: &mut Sector, write: bool) -> Result<(), ()> {
    if lba as usize > COUNT || (write && lba == 0) {
        return Err(());
    }
    unsafe {
        Port::<u8>::new(0x1f6).write(0xf0);
        delay();
        wait(false)?;
        Port::<u8>::new(0x1f2).write(1);
        Port::<u8>::new(0x1f3).write(lba);
        Port::<u8>::new(0x1f4).write(0);
        Port::<u8>::new(0x1f5).write(0);
        let mut command = Port::<u8>::new(0x1f7);
        command.write(if write { 0x30 } else { 0x20 });
        delay();
        wait(true)?;
        let mut data = Port::<u16>::new(0x1f0);
        for pair in sector.chunks_exact_mut(2) {
            if write {
                data.write(u16::from_le_bytes([pair[0], pair[1]]));
            } else {
                pair.copy_from_slice(&data.read().to_le_bytes());
            }
        }
        delay();
        wait(false)?;
        if write {
            command.write(0xe7); // FLUSH CACHE
            delay();
            wait(false)?;
        }
    }
    Ok(())
}

pub(crate) fn valid(name: &str) -> bool {
    (1..=32).contains(&name.len())
        && !matches!(name, "." | "..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

pub struct Volume {
    names: [Option<String>; COUNT],
}

impl Volume {
    pub fn mount(fs: &mut crate::vfs::FileSystem) -> Result<Self, ()> {
        let mut sector = [0; 512];
        transfer(0, &mut sector, false)?;
        if !sector.starts_with(MAGIC) {
            return Err(());
        }
        let mut volume = Self {
            names: core::array::from_fn(|_| None),
        };
        fs.mkdir("disk");
        for i in 0..COUNT {
            transfer(i as u8 + 1, &mut sector, false)?;
            if sector[0] == 0 {
                continue;
            }
            let name = core::str::from_utf8(&sector[1..1 + sector[0] as usize]).map_err(|_| ())?;
            let size = u16::from_le_bytes([sector[34], sector[35]]) as usize;
            if !valid(name) || size > 512 - HEADER || volume.find(name).is_some() {
                return Err(());
            }
            fs.write_file(
                &alloc::format!("disk/{}", name),
                &sector[HEADER..HEADER + size],
            );
            volume.names[i] = Some(name.into());
        }
        Ok(volume)
    }

    fn find(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n.as_deref() == Some(name))
    }

    pub fn update(&mut self, name: &str, content: Option<&[u8]>) -> bool {
        if !valid(name) {
            return false;
        }
        let mut sector = [0; 512];
        let slot = if let Some(bytes) = content {
            if bytes.len() > 512 - HEADER {
                return false;
            }
            sector[0] = name.len() as u8;
            sector[1..1 + name.len()].copy_from_slice(name.as_bytes());
            sector[34..36].copy_from_slice(&(bytes.len() as u16).to_le_bytes());
            sector[HEADER..HEADER + bytes.len()].copy_from_slice(bytes);
            self.find(name)
                .or_else(|| self.names.iter().position(Option::is_none))
        } else {
            self.find(name)
        };
        let Some(i) = slot else {
            return false;
        };
        if transfer(i as u8 + 1, &mut sector, true).is_err() {
            return false;
        }
        self.names[i] = content.map(|_| name.into());
        true
    }
}
