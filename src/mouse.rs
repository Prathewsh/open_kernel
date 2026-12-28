//! PS/2 mouse with optional IntelliMouse wheel packets.
use spin::Mutex;
use x86_64::instructions::port::Port;

fn ready(mask: u8, expected: u8) -> Option<()> {
    for _ in 0..50_000 {
        if unsafe { Port::<u8>::new(0x64).read() } & mask == expected {
            return Some(());
        }
        core::hint::spin_loop();
    }
    None
}
fn send(port: u16, value: u8) -> Option<()> {
    ready(2, 0)?;
    unsafe {
        Port::<u8>::new(port).write(value);
    }
    Some(())
}
fn receive() -> Option<u8> {
    ready(1, 1)?;
    Some(unsafe { Port::<u8>::new(0x60).read() })
}
fn command(value: u8) -> Option<()> {
    send(0x64, 0xd4)?;
    send(0x60, value)?;
    (receive()? == 0xfa).then_some(())
}
fn configure() -> Option<u8> {
    send(0x64, 0xa8)?;
    send(0x64, 0x20)?;
    let config = receive()?;
    send(0x64, 0x60)?;
    send(0x60, (config | 2) & !0x20)?;
    command(0xf6)?;
    // The IntelliMouse sample-rate sequence unlocks the fourth byte.
    for rate in [200, 100, 80] {
        command(0xf3)?;
        command(rate)?;
    }
    command(0xf2)?;
    let id = receive()?;
    command(0xf4)?;
    Some(id)
}
pub fn init() {
    if let Some(id) = configure() {
        PACKET.lock().id = id;
        unsafe {
            crate::pic::PICS.lock().write_masks(!0x17, !0x10);
        }
        crate::serial_println!("[OK] PS/2 mouse (ID {})", id);
    }
}
struct Packet {
    bytes: [u8; 4],
    id: u8,
    count: usize,
    down: bool,
    right: bool,
}
static PACKET: Mutex<Packet> = Mutex::new(Packet {
    bytes: [0; 4],
    id: 0,
    count: 0,
    down: false,
    right: false,
});
pub fn byte(value: u8) {
    let mut p = PACKET.lock();
    let i = p.count;
    if i == 0 && value & 8 == 0 {
        return;
    }
    p.bytes[i] = value;
    let size = if matches!(p.id, 3 | 4) { 4 } else { 3 };
    p.count = (i + 1) % size;
    if p.count != 0 {
        return;
    }
    let [flags, x, y, z] = p.bytes;
    let right = flags & 2 != 0;
    let right_press = right && !p.right;
    p.right = right;
    let down = flags & 1 != 0;
    use crate::interrupts::PointerAction::*;
    let action = if right_press {
        RightPress
    } else {
        match (p.down, down) {
            (false, false) => Move,
            (false, true) => Press,
            (true, true) => Drag,
            (true, false) => Release,
        }
    };
    p.down = down;
    if flags & 0xc0 != 0 {
        if matches!(action, Press | Release | RightPress) {
            crate::interrupts::pointer(0, 0, action);
        }
    } else if matches!(action, Press | Release | RightPress) || x != 0 || y != 0 {
        let dx = x as i32 - ((flags as i32 & 16) << 4);
        let dy = ((flags as i32 & 32) << 3) - y as i32;
        crate::interrupts::pointer(dx, dy, action);
    }
    let wheel = match p.id {
        3 => z as i8,
        4 => (z as i8) << 4 >> 4,
        _ => 0,
    };
    if wheel != 0 {
        crate::interrupts::wheel(wheel);
    }
}
