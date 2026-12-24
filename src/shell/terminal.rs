//! A desktop command must run after the user callback yields: it may
//! itself launch a user program, and the process lock must be free.
use alloc::{format, string::String};
use core::fmt::{self, Write};
use spin::Mutex;

static COMMAND: Mutex<Option<String>> = Mutex::new(None);
static OUTPUT: Mutex<Output> = Mutex::new(Output {
    bytes: [0; 8192],
    len: 0,
    active: false,
});

struct Output {
    bytes: [u8; 8192],
    len: usize,
    active: bool,
}

impl Write for Output {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for byte in s.bytes() {
            if self.len == self.bytes.len() {
                self.bytes.copy_within(1024.., 0);
                self.len -= 1024;
            }
            self.bytes[self.len] = byte;
            self.len += 1;
        }
        Ok(())
    }
}

pub fn capture(args: fmt::Arguments) -> bool {
    let mut out = OUTPUT.lock();
    if out.active {
        let _ = out.write_fmt(args);
    }
    out.active
}

pub fn submit(line: &str) -> i64 {
    if line.len() > 128 || !line.bytes().all(|b| b.is_ascii_graphic() || b == b' ') {
        return -1;
    }
    *COMMAND.lock() = Some(line.into());
    0
}

pub fn execute() {
    let Some(line) = COMMAND.lock().take() else {
        return;
    };
    let cmd = line.trim();
    {
        let mut out = OUTPUT.lock();
        out.len = 0;
        out.active = true;
    }
    crate::serial_println!("{}", line);
    match cmd.split_whitespace().next() {
        Some("gui") => {
            let response = super::web::command("gui", cmd.get(4..).unwrap_or(""))
                .unwrap_or_else(|e| format!("Error: {}", e));
            capture(format_args!("{}", response));
        }
        Some("clear") => crate::print!("\x0c"),
        Some("desktop") => crate::println!("The desktop is already open. Use Tab to switch views."),
        Some("panic") => crate::println!("Use the full-screen shell for the kernel panic test."),
        _ => super::handle_command(cmd),
    }
    OUTPUT.lock().active = false;
}

pub fn read(offset: usize, dst: &mut [u8]) -> i64 {
    let out = OUTPUT.lock();
    let count = out.len.saturating_sub(offset).min(dst.len());
    if count > 0 {
        dst[..count].copy_from_slice(&out.bytes[offset..offset + count]);
    }
    count as i64
}

pub fn prompt(dst: &mut [u8]) -> i64 {
    let prompt = format!(
        "{}:{}> ",
        *super::PROMPT.lock(),
        crate::vfs::get_current_directory()
    );
    let n = prompt.len().min(dst.len());
    dst[..n].copy_from_slice(&prompt.as_bytes()[prompt.len() - n..]);
    n as i64
}
