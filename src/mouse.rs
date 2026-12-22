//! Standard three-byte PS/2 packets on the auxiliary controller port.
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
fn configure() -> Option<()> {
    send(0x64, 0xa8)?;
    send(0x64, 0x20)?;
    let config = receive()?;
    send(0x64, 0x60)?;
    send(0x60, (config | 2) & !0x20)?;
    for cmd in [0xf6, 0xf4] {
        send(0x64, 0xd4)?;
        send(0x60, cmd)?;
        if receive()? != 0xfa {
            return None;
        }
    }
    Some(())
}
pub fn init() {
    if configure().is_some() {
        unsafe {
            crate::pic::PICS.lock().write_masks(!0x17, !0x10);
        }
        crate::serial_println!("[OK] PS/2 mouse");
    }
}
struct Packet {
    bytes: [u8; 3],
    count: usize,
    down: bool,
}
static PACKET: Mutex<Packet> = Mutex::new(Packet {
    bytes: [0; 3],
    count: 0,
    down: false,
});
pub fn byte(value: u8) {
    let mut p = PACKET.lock();
    let i = p.count;
    if i == 0 && value & 8 == 0 {
        return;
    }
    p.bytes[i] = value;
    p.count = (i + 1) % 3;
    if i != 2 {
        return;
    }
    let [flags, x, y] = p.bytes;
    let down = flags & 1 != 0;
    let click = down && !p.down;
    p.down = down;
    if flags & 0xc0 == 0 && (click || x != 0 || y != 0) {
        let dx = x as i32 - ((flags as i32 & 16) << 4);
        let dy = ((flags as i32 & 32) << 3) - y as i32;
        crate::interrupts::pointer(dx, dy, click);
    }
}
