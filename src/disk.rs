//! Volume on the primary IDE slave. Sector zero identifies our format.
//! Each of the next 32 sectors contains a file or directory. Byte 33 holds the parent
//! sector (zero for legacy root files). A size of 0xffff denotes a directory.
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

const DIRECTORY: u16 = u16::MAX;

pub struct Volume {
    paths: [Option<String>; COUNT],
}

impl Volume {
    pub fn mount(fs: &mut crate::vfs::FileSystem) -> Result<Self, ()> {
        let mut sector = [0; 512];
        transfer(0, &mut sector, false)?;
        if !sector.starts_with(MAGIC) {
            return Err(());
        }
        let mut volume = Self {
            paths: core::array::from_fn(|_| None),
        };
        fs.mkdir("disk");
        let mut entries = alloc::vec![[0u8;512]; COUNT];
        for (i, entry) in entries.iter_mut().enumerate() {
            transfer(i as u8 + 1, entry, false)?;
        }
        // A child can occupy a lower numbered slot than its parent.
        loop {
            let mut progress = false;
            for (i, entry) in entries.iter_mut().enumerate() {
                let n = entry[0] as usize;
                if n == 0 {
                    continue;
                }
                if n > 32 || entry[33] as usize > COUNT {
                    return Err(());
                }
                let name = core::str::from_utf8(&entry[1..1 + n]).map_err(|_| ())?;
                if !valid(name) {
                    return Err(());
                }
                let path = if entry[33] == 0 {
                    String::from(name)
                } else {
                    let Some(parent) = &volume.paths[entry[33] as usize - 1] else {
                        continue;
                    };
                    alloc::format!("{parent}/{name}")
                };
                if path.len() > 255 || volume.find(&path).is_some() {
                    return Err(());
                }
                let size = u16::from_le_bytes([entry[34], entry[35]]);
                let full = alloc::format!("disk/{path}");
                let ok = if size == DIRECTORY {
                    fs.mkdir(&full)
                } else {
                    size as usize <= 512 - HEADER
                        && fs.write_file(&full, &entry[HEADER..HEADER + size as usize])
                };
                if !ok {
                    return Err(());
                }
                volume.paths[i] = Some(path);
                entry[0] = 0;
                progress = true;
            }
            if !progress {
                break;
            }
        }
        if entries.iter().any(|e| e[0] != 0) {
            return Err(());
        }
        Ok(volume)
    }

    fn find(&self, path: &str) -> Option<usize> {
        self.paths.iter().position(|n| n.as_deref() == Some(path))
    }

    fn set_name(&self, sector: &mut Sector, path: &str) -> Option<()> {
        let (parent, name) = match path.rsplit_once('/') {
            Some((dir, name)) => (self.find(dir)? + 1, name),
            None => (0, path),
        };
        if path.len() > 255 || !valid(name) {
            return None;
        }
        sector[..33].fill(0);
        sector[0] = name.len() as u8;
        sector[1..1 + name.len()].copy_from_slice(name.as_bytes());
        sector[33] = parent as u8;
        Some(())
    }

    pub fn store(&mut self, path: &str, file: Option<&[u8]>) -> Option<()> {
        let i = self
            .find(path)
            .or_else(|| self.paths.iter().position(Option::is_none))?;
        let mut sector = [0; 512];
        self.set_name(&mut sector, path)?;
        let size = if let Some(bytes) = file {
            if bytes.len() > 512 - HEADER {
                return None;
            }
            sector[HEADER..HEADER + bytes.len()].copy_from_slice(bytes);
            bytes.len() as u16
        } else {
            DIRECTORY
        };
        sector[34..36].copy_from_slice(&size.to_le_bytes());
        transfer(i as u8 + 1, &mut sector, true).ok()?;
        self.paths[i] = Some(path.into());
        Some(())
    }

    pub fn remove(&mut self, path: &str) -> Option<()> {
        let i = self.find(path)?;
        transfer(i as u8 + 1, &mut [0; 512], true).ok()?;
        self.paths[i] = None;
        Some(())
    }

    pub fn rename(&mut self, from: &str, to: &str) -> Option<()> {
        let i = self.find(from)?;
        let prefix = alloc::format!("{from}/");
        if self.find(to).is_some()
            || to.starts_with(&prefix)
            || self
                .paths
                .iter()
                .flatten()
                .any(|p| p.starts_with(&prefix) && p.len() - from.len() + to.len() > 255)
        {
            return None;
        }
        let mut sector = [0; 512];
        transfer(i as u8 + 1, &mut sector, false).ok()?;
        self.set_name(&mut sector, to)?;
        transfer(i as u8 + 1, &mut sector, true).ok()?;
        // Children still point to the same parent sector.
        for path in self.paths.iter_mut().flatten() {
            if path == from || path.starts_with(&prefix) {
                path.replace_range(..from.len(), to);
            }
        }
        Some(())
    }
}
