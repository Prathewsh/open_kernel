use alloc::{
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use x86_64::instructions::port::Port;

const FILE: &str = "/home/download.exe";

fn exchange(line: &str) -> Result<Vec<u8>, String> {
    if line.len() > 200 || !line.bytes().all(|b| b.is_ascii_graphic() || b == b' ') {
        return Err("Expected a short ASCII query or URL".into());
    }
    let deadline = crate::scheduler::uptime_ticks() + 1500;
    let wait = |mask: u8| {
        let mut status = Port::<u8>::new(0x2fd);
        loop {
            let flags = unsafe { status.read() };
            if flags == 255 || crate::scheduler::uptime_ticks() >= deadline {
                return Err("Web bridge unavailable or timed out".to_string());
            }
            if flags & mask != 0 {
                return Ok(());
            }
            core::hint::spin_loop();
        }
    };
    let mut data = Port::<u8>::new(0x2f8);
    unsafe {
        Port::<u8>::new(0x2fb).write(3);
        Port::<u8>::new(0x2f9).write(0);
        Port::<u8>::new(0x2fa).write(7);
    }
    for b in line.bytes().chain([b'\n']) {
        wait(32)?;
        unsafe {
            data.write(b);
        }
    }
    let mut read = || -> Result<u8, String> {
        wait(1)?;
        Ok(unsafe { data.read() })
    };
    let status = read()?;
    let size = u16::from_le_bytes([read()?, read()?]) as usize;
    if size > 24576 {
        return Err("Invalid response".into());
    }
    let mut bytes = vec![0; size];
    for b in &mut bytes {
        *b = read()?;
    }
    if status != 0 {
        return Err(clean(&bytes));
    }
    Ok(bytes)
}

fn clean(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| {
            if b == b'\n' || b.is_ascii_graphic() {
                b as char
            } else {
                ' '
            }
        })
        .collect()
}

pub fn command(cmd: &str, args: &str) -> Result<String, String> {
    if args.is_empty() && !matches!(cmd, "next" | "prev") {
        return Ok("DuckDuckGo | web <query> or web https://...\nweb <link number> | next | prev | download <URL or number>".into());
    }
    let bytes = exchange(&format!("{} {}", cmd, args))?;
    if cmd != "download" {
        return Ok(clean(&bytes));
    }
    if !bytes.starts_with(b"MZ") {
        return Err("Expected a Windows PE executable".into());
    }
    if !crate::vfs::create_download(FILE, &bytes) {
        return Err(format!("Cannot save. Remove {} first with rm", FILE));
    }
    Ok(format!(
        "Saved {} bytes in RAM. To execute: run {}",
        bytes.len(),
        FILE
    ))
}
