//! One synchronous user process at a time, on the bootloader's identity map.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use x86_64::{
    registers::control::Cr3,
    structures::idt::{InterruptDescriptorTable, InterruptStackFrame},
    PrivilegeLevel, VirtAddr,
};

pub const APPS: [(&str, &[u8]); 4] = [
    (
        "bin/note",
        include_bytes!(concat!(env!("OUT_DIR"), "/note")),
    ),
    (
        "bin/hello",
        include_bytes!(concat!(env!("OUT_DIR"), "/hello")),
    ),
    (
        "bin/ticks",
        include_bytes!(concat!(env!("OUT_DIR"), "/ticks")),
    ),
    (
        "bin/fault",
        include_bytes!(concat!(env!("OUT_DIR"), "/fault")),
    ),
];

const BASE: u64 = 0x2000_0000_0000;
const CODE_SIZE: usize = 32768;
const STACK: u64 = BASE + CODE_SIZE as u64 + 4096;
const STACK_SIZE: usize = 32768;
static IN_DESKTOP: AtomicBool = AtomicBool::new(false);
const DESKTOP: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/desktop"));
const USER: u64 = 5; // present + user
const RW: u64 = 2;
const NX: u64 = 1 << 63;
static DEADLINE: AtomicU64 = AtomicU64::new(u64::MAX);

#[repr(C, align(4096))]
struct Space {
    root: [u64; 512],
    pdpt: [u64; 512],
    pd: [u64; 512],
    pt: [u64; 512],
    code: [u8; CODE_SIZE],
    stack: [u8; STACK_SIZE],
    desktop_stack: [u8; STACK_SIZE],
}

static SPACE: spin::Mutex<Space> = spin::Mutex::new(Space {
    root: [0; 512],
    pdpt: [0; 512],
    pd: [0; 512],
    pt: [0; 512],
    code: [0; CODE_SIZE],
    stack: [0; STACK_SIZE],
    desktop_stack: [0; STACK_SIZE],
});

core::arch::global_asm!(include_str!("user.S"));
extern "sysv64" {
    fn enter_user(root: u64, entry: u64, sp: u64, event: u64) -> i64;
    fn leave_user(status: i64) -> !;
    fn syscall_gate();
}

pub fn install_gate(idt: &mut InterruptDescriptorTable) {
    unsafe {
        idt[0x80u8]
            .set_handler_addr(VirtAddr::from_ptr(syscall_gate as *const ()))
            .set_privilege_level(PrivilegeLevel::Ring3);
    }
}

pub fn abort_user(frame: &InterruptStackFrame, status: i64) {
    if frame.code_segment.rpl() == PrivilegeLevel::Ring3 {
        unsafe { leave_user(status) }
    }
}

pub fn check_timeout(frame: &InterruptStackFrame) {
    if crate::scheduler::uptime_ticks() >= DEADLINE.load(Ordering::Relaxed) {
        abort_user(frame, -100);
    }
}

fn in_stack(ptr: u64, len: u64) -> bool {
    ptr >= STACK
        && ptr
            .checked_add(len)
            .is_some_and(|end| end <= STACK + STACK_SIZE as u64)
}

#[no_mangle]
extern "sysv64" fn user_service(number: u64, ptr: u64, len: u64, dest: u64, capacity: u64) -> i64 {
    if (11..=18).contains(&number) && !IN_DESKTOP.load(Ordering::Relaxed) {
        return -1;
    }
    if number == 17 || number == 18 {
        return if crate::driver::with_display(|display| {
            if number == 17 {
                display.shadow(ptr, len);
            } else {
                display.set_clip(ptr, len);
            }
        }) {
            0
        } else {
            -1
        };
    }
    if number == 16 {
        return match ptr {
            0 => crate::graphics::native_size() as i64,
            1 => {
                if crate::driver::configure_display((len >> 32) as usize, len as u32 as usize, dest)
                {
                    0
                } else {
                    -1
                }
            }
            _ => -1,
        };
    }
    if number == 15 {
        if capacity != 732 || !in_stack(dest, capacity) {
            return -1;
        }
        let request =
            unsafe { core::slice::from_raw_parts_mut(dest as *mut u8, capacity as usize) };
        return crate::vfs::desktop_file(ptr, len as usize, request).unwrap_or(-1);
    }
    if number == 14 {
        return if crate::driver::with_display(|display| display.wallpaper(ptr != 0, len, dest)) {
            0
        } else {
            -1
        };
    }
    if number == 12 || number == 13 {
        if !in_stack(dest, capacity) || capacity > 1024 {
            return -1;
        }
        let dst = unsafe { core::slice::from_raw_parts_mut(dest as *mut u8, capacity as usize) };
        return if number == 12 {
            crate::shell::terminal::read(ptr as usize, dst)
        } else {
            crate::shell::terminal::prompt(dst)
        };
    }
    if number == 4 {
        return crate::graphics::size() as i64;
    }
    if number == 5 {
        return if crate::driver::with_display(|display| {
            display.fill_rect(ptr, len, dest as u32, capacity.min(256) as usize)
        }) {
            0
        } else {
            -1
        };
    }
    if number == 8 {
        let t = crate::rtc::read_rtc();
        return t.hour as i64 * 60 + t.minute as i64;
    }
    if number == 9 {
        return crate::allocator::heap_stats().0 as i64;
    }
    if number == 10 {
        if !in_stack(dest, capacity) || capacity < 33 {
            return -1;
        }
        let mut fs = crate::vfs::FS.lock();
        let Some(files) = fs.list_directory("/disk") else {
            return -1;
        };
        let Some((name, _)) = files.get(ptr as usize) else {
            return 0;
        };
        unsafe {
            core::ptr::copy_nonoverlapping(name.as_ptr(), dest as *mut u8, name.len());
        }
        return name.len() as i64;
    }
    if number == 2 {
        return crate::scheduler::uptime_ticks() as i64;
    }
    if len > 1024
        || !((ptr >= BASE
            && ptr
                .checked_add(len)
                .is_some_and(|end| end <= BASE + CODE_SIZE as u64))
            || in_stack(ptr, len))
    {
        return -1;
    }
    // Mappings stay fixed and the sole user thread is stopped.
    let bytes = unsafe { core::slice::from_raw_parts(ptr as *const u8, len as usize) };
    let Ok(text) = core::str::from_utf8(bytes) else {
        return -1;
    };
    match number {
        11 => crate::shell::terminal::submit(text),
        1 => {
            crate::serial_print!("{}", text);
            crate::print!("{}", text);
            len as i64
        }
        6 => {
            if !crate::driver::with_display(|display| {
                display.draw_text(dest, text, capacity as u32, (capacity >> 32) as usize)
            }) {
                return -1;
            }
            0
        }
        7 => {
            if crate::vfs::write_file_string("/disk/note", text) {
                0
            } else {
                -1
            }
        }
        3 => {
            if !crate::disk::valid(text) || !in_stack(dest, capacity) {
                return -1;
            }
            let path = alloc::format!("/disk/{}", text);
            let Some(data) = crate::vfs::FS.lock().read_file(&path) else {
                return -1;
            };
            let count = data.len().min(capacity as usize);
            // Only the stack is writable. The source is a private kernel copy.
            unsafe {
                core::ptr::copy_nonoverlapping(data.as_ptr(), dest as *mut u8, count);
            }
            count as i64
        }
        _ => -1,
    }
}

// ELF64 little-endian ET_EXEC with exactly one RX PT_LOAD at BASE.
fn segment(file: &[u8]) -> Option<&[u8]> {
    if file.len() < 120 || &file[..7] != b"\x7fELF\x02\x01\x01" {
        return None;
    }
    let word = |i: usize| u64::from_le_bytes(file[i..i + 8].try_into().unwrap());
    if word(16) != 0x1_003e_0002
        || word(24) != BASE
        || word(32) != 64
        || &file[52..58] != [64, 0, 56, 0, 1, 0]
        || word(64) != 0x5_0000_0001
        || word(80) != BASE
        || word(96) != word(104)
        || !(1..=CODE_SIZE as u64).contains(&word(96))
    {
        return None;
    }
    let offset = word(72) as usize;
    file.get(offset..offset.checked_add(word(96) as usize)?)
}

fn kernel_root() -> u64 {
    Cr3::read().0.start_address().as_u64()
}

mod pe;

pub fn run(path: &str) -> Result<i64, &'static str> {
    let path = crate::vfs::resolve_path(path);
    let image = crate::vfs::FS
        .lock()
        .read_file(&path)
        .ok_or("file not found")?;
    if image.starts_with(b"MZ") {
        return pe::run(&image);
    }
    segment(&image).ok_or("invalid or unsupported ELF")?;
    // Only ship known applications while the exception handlers and ABI are limited.
    if !APPS.iter().any(|(_, bytes)| *bytes == image.as_slice()) {
        return Err("unknown binary");
    }
    execute(&image, None)
}

// The desktop is dispatched once per input event. Its bottom stack area
// holds user-owned state until it exits. Other programs always start clean.
pub fn desktop(event: u64) -> Result<i64, &'static str> {
    execute(DESKTOP, Some(event))
}

fn execute(image: &[u8], event: Option<u64>) -> Result<i64, &'static str> {
    let text = segment(image).ok_or("invalid or unsupported ELF")?;
    let mut guard = SPACE.try_lock().ok_or("process busy")?;
    let s = &mut *guard;
    let index = (BASE >> 39) as usize;
    // The bootloader identity maps kernel pages. Clear user access on every
    // inherited top-level entry, including firmware and the heap.
    let root = kernel_root() as *const u64;
    unsafe {
        for (i, entry) in s.root.iter_mut().enumerate() {
            *entry = root.add(i).read_volatile() & !4;
        }
    }
    if s.root[index] & 1 != 0 {
        return Err("user address range occupied");
    }
    s.root[index] = s.pdpt.as_ptr() as u64 | USER | RW;
    s.pdpt[0] = s.pd.as_ptr() as u64 | USER | RW;
    s.pd[0] = s.pt.as_ptr() as u64 | USER | RW;
    for page in 0..CODE_SIZE / 4096 {
        s.pt[page] = (s.code.as_ptr() as u64 + (page * 4096) as u64) | USER;
    }
    // Leave an unmapped guard page between code and stack.
    let stack = if event.is_some() {
        &mut s.desktop_stack
    } else {
        &mut s.stack
    };
    for page in 0..STACK_SIZE / 4096 {
        s.pt[CODE_SIZE / 4096 + 1 + page] =
            (stack.as_ptr() as u64 + (page * 4096) as u64) | USER | RW | NX;
    }
    if event.is_none() || event == Some(0) {
        stack.fill(0);
    }
    // Reload the desktop image after a command may have reused the code pages.
    if event.is_none() || matches!(event, Some(0 | 257)) {
        s.code.fill(0);
        s.code[..text.len()].copy_from_slice(text);
    }
    IN_DESKTOP.store(event.is_some(), Ordering::Relaxed);
    let result = x86_64::instructions::interrupts::without_interrupts(|| unsafe {
        use x86_64::registers::model_specific::{Efer, EferFlags};
        Efer::update(|flags| flags.insert(EferFlags::NO_EXECUTE_ENABLE));
        DEADLINE.store(
            crate::scheduler::uptime_ticks() + 5 * crate::scheduler::TICKS_PER_SECOND,
            Ordering::Relaxed,
        );
        let result = enter_user(
            s.root.as_ptr() as u64,
            BASE,
            STACK + STACK_SIZE as u64 - if event.is_some() { 8 } else { 0 },
            event.unwrap_or(0),
        );
        DEADLINE.store(u64::MAX, Ordering::Relaxed);
        result
    });
    IN_DESKTOP.store(false, Ordering::Relaxed);
    if event.is_none() || !matches!(result, 0 | 2) {
        stack.fill(0);
        s.code.fill(0);
    }
    Ok(result)
}

pub fn print_vmap() {
    let space = SPACE.lock();
    let msg = alloc::format!(
        "Kernel CR3 {:#x}\nUser CR3 {:#x} (idle) code {:#x} RX stack {:#x} RW/NX",
        kernel_root(),
        space.root.as_ptr() as u64,
        BASE,
        STACK
    );
    crate::serial_println!("{}", msg);
    crate::println!("{}", msg);
}
