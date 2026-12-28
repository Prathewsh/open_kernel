use lazy_static::lazy_static;
use x86_64::structures::idt::{InterruptDescriptorTable, InterruptStackFrame, PageFaultErrorCode};

use crate::gdt;
use crate::input;
use crate::pic::{InterruptIndex, PICS};
use crate::scheduler;
use crate::{print, println, serial_print, serial_println};

lazy_static! {
    static ref IDT: InterruptDescriptorTable = {
        let mut idt = InterruptDescriptorTable::new();

        // CPU exceptions
        idt.breakpoint.set_handler_fn(breakpoint_handler);
        idt.general_protection_fault
            .set_handler_fn(general_protection_fault_handler);
        idt.page_fault.set_handler_fn(page_fault_handler);
        unsafe {
            idt.double_fault
                .set_handler_fn(double_fault_handler)
                .set_stack_index(gdt::DOUBLE_FAULT_IST_INDEX);
        }

        crate::process_memory::install_gate(&mut idt);
        idt.invalid_opcode.set_handler_fn(invalid_opcode);
        idt.divide_error.set_handler_fn(divide_error);

        // Hardware interrupts
        idt[InterruptIndex::Timer.as_u8()].set_handler_fn(timer_handler);
        idt[44u8].set_handler_fn(mouse_handler);
        idt[InterruptIndex::Keyboard.as_u8()].set_handler_fn(keyboard_handler);
        idt[InterruptIndex::Serial1.as_u8()].set_handler_fn(serial_handler);

        idt
    };
}

pub fn init() {
    IDT.load();
}

// ── CPU exception handlers ────────────────────────────────────────────────────

extern "x86-interrupt" fn invalid_opcode(frame: InterruptStackFrame) {
    crate::process_memory::abort_user(&frame, -6);
    panic!("invalid kernel opcode: {:?}", frame);
}

extern "x86-interrupt" fn divide_error(frame: InterruptStackFrame) {
    crate::process_memory::abort_user(&frame, -1);
    panic!("kernel divide error: {:?}", frame);
}

extern "x86-interrupt" fn breakpoint_handler(stack_frame: InterruptStackFrame) {
    serial_println!("EXCEPTION: BREAKPOINT\n{:#?}", stack_frame);
    println!("EXCEPTION: BREAKPOINT");
}

extern "x86-interrupt" fn double_fault_handler(
    stack_frame: InterruptStackFrame,
    _error_code: u64,
) -> ! {
    panic!("EXCEPTION: DOUBLE FAULT\n{:#?}", stack_frame);
}

extern "x86-interrupt" fn page_fault_handler(
    stack_frame: InterruptStackFrame,
    error_code: PageFaultErrorCode,
) {
    crate::process_memory::abort_user(&stack_frame, -14);
    use x86_64::registers::control::Cr2;
    serial_println!("EXCEPTION: PAGE FAULT");
    serial_println!("  Accessed address : {:?}", Cr2::read());
    serial_println!("  Error code       : {:?}", error_code);
    serial_println!("{:#?}", stack_frame);
    panic!("unhandled page fault");
}

extern "x86-interrupt" fn general_protection_fault_handler(
    stack_frame: InterruptStackFrame,
    error_code: u64,
) {
    crate::process_memory::abort_user(&stack_frame, -13);
    panic!(
        "EXCEPTION: GENERAL PROTECTION FAULT (error={:#x})\n{:#?}",
        error_code, stack_frame
    );
}

// ── Hardware interrupt handlers ───────────────────────────────────────────────

extern "x86-interrupt" fn timer_handler(stack_frame: InterruptStackFrame) {
    // Every tick: acknowledge the interrupt so the PIC sends the next one.
    scheduler::on_timer_tick();
    if crate::shell::desktop_active()
        && scheduler::uptime_ticks() % scheduler::TICKS_PER_SECOND == 0
    {
        EVENTS.lock().push(KeyEvent::Clock);
    }
    unsafe {
        PICS.lock()
            .notify_end_of_interrupt(InterruptIndex::Timer.as_u8())
    }
    crate::process_memory::check_timeout(&stack_frame);
}

fn controller_byte() {
    use x86_64::instructions::port::Port;
    let status = unsafe { Port::<u8>::new(0x64).read() };
    if status & 1 == 0 {
        return;
    }
    let data = unsafe { Port::<u8>::new(0x60).read() };
    if status & 32 != 0 {
        crate::mouse::byte(data);
    } else if let Some(event) = scancode_to_event(data) {
        EVENTS.lock().push(event);
    }
}

extern "x86-interrupt" fn keyboard_handler(_: InterruptStackFrame) {
    controller_byte();
    unsafe {
        PICS.lock()
            .notify_end_of_interrupt(InterruptIndex::Keyboard.as_u8())
    }
}
extern "x86-interrupt" fn mouse_handler(_: InterruptStackFrame) {
    controller_byte();
    unsafe { PICS.lock().notify_end_of_interrupt(44) }
}

// The desktop receives the action in the two high bits of the event.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PointerAction {
    Move = 0,
    Press = 1,
    Drag = 2,
    Release = 3,
    RightPress = 4,
}

pub fn pointer(x: i32, y: i32, action: PointerAction) {
    if crate::shell::desktop_active() {
        EVENTS.lock().push(KeyEvent::Pointer(x, y, action));
    }
}

pub fn wheel(delta: i8) {
    if crate::shell::desktop_active() {
        EVENTS.lock().push(KeyEvent::Wheel(delta));
    }
}

extern "x86-interrupt" fn serial_handler(_stack_frame: InterruptStackFrame) {
    use x86_64::instructions::port::Port;

    while serial_received() {
        let byte: u8 = unsafe { Port::new(0x3F8).read() };
        if let Some(event) = serial_byte_to_event(byte) {
            if crate::shell::desktop_active() {
                SERIAL_PENDING.store(true, core::sync::atomic::Ordering::Relaxed);
            }
            EVENTS.lock().push(event);
        }
    }

    unsafe {
        PICS.lock()
            .notify_end_of_interrupt(InterruptIndex::Serial1.as_u8())
    }
}

static SERIAL_PENDING: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

pub fn desktop_event() -> Option<KeyEvent> {
    x86_64::instructions::interrupts::without_interrupts(|| {
        if SERIAL_PENDING.swap(false, core::sync::atomic::Ordering::Relaxed) {
            Some(KeyEvent::Escape)
        } else {
            EVENTS.lock().pop()
        }
    })
}

#[derive(Clone, Copy)]
pub enum KeyEvent {
    Navigation(u8),
    Wheel(i8),
    Clock,
    Escape,
    Pointer(i32, i32, PointerAction),
    Char(char),
    Backspace,
    Enter,
}

fn handle_key_event(event: KeyEvent) {
    match event {
        KeyEvent::Wheel(_)
        | KeyEvent::Navigation(_)
        | KeyEvent::Clock
        | KeyEvent::Escape
        | KeyEvent::Pointer(..) => {}
        KeyEvent::Char(ch) => {
            input::push_char(ch);
            serial_print!("{}", ch);
            print!("{}", ch);
        }
        KeyEvent::Backspace => {
            if input::backspace() {
                serial_print!("\x08 \x08");
                print!("\x08");
            }
        }
        KeyEvent::Enter => {
            input::commit_line();
            serial_println!();
            println!();
        }
    }
}

// Interrupt producers never allocate or take a console lock. The consumer
// masks local interrupts only while accessing the queue.
const CAPACITY: usize = 256;
struct Events {
    slots: [Option<KeyEvent>; CAPACITY],
    head: usize,
    len: usize,
    dropped: u64,
}

impl Events {
    fn push(&mut self, event: KeyEvent) {
        // Coalesce motion without crossing buttons, direction changes or keys.
        let last = (self.head + self.len + CAPACITY - 1) % CAPACITY;
        match (&mut self.slots[last], event) {
            (Some(KeyEvent::Pointer(x, y, prev)), KeyEvent::Pointer(dx, dy, action))
                if *prev == action
                    && matches!(action, PointerAction::Move | PointerAction::Drag)
                    && x.signum() * dx.signum() >= 0
                    && y.signum() * dy.signum() >= 0 =>
            {
                *x = x.saturating_add(dx);
                *y = y.saturating_add(dy);
                return;
            }
            (Some(KeyEvent::Wheel(prev)), KeyEvent::Wheel(delta))
                if prev.signum() == delta.signum() =>
            {
                *prev = prev.saturating_add(delta);
                return;
            }
            _ => {}
        }
        if self.len == CAPACITY {
            self.dropped = self.dropped.saturating_add(1);
            return;
        }
        self.slots[(self.head + self.len) % CAPACITY] = Some(event);
        self.len += 1;
    }

    fn pop(&mut self) -> Option<KeyEvent> {
        if self.len == 0 {
            return None;
        }
        let event = self.slots[self.head].take();
        self.head = (self.head + 1) % CAPACITY;
        self.len -= 1;
        event
    }
}

static EVENTS: spin::Mutex<Events> = spin::Mutex::new(Events {
    slots: [None; CAPACITY],
    head: 0,
    len: 0,
    dropped: 0,
});

pub fn input_pending() -> bool {
    x86_64::instructions::interrupts::without_interrupts(|| EVENTS.lock().len != 0)
}

pub fn dropped_events() -> u64 {
    x86_64::instructions::interrupts::without_interrupts(|| EVENTS.lock().dropped)
}

pub fn process_input() {
    // Bound dispatch time and execute each command before echoing the next.
    for _ in 0..64 {
        let event = x86_64::instructions::interrupts::without_interrupts(|| EVENTS.lock().pop());
        let Some(event) = event else { break };
        handle_key_event(event);
        if matches!(event, KeyEvent::Enter) {
            break;
        }
    }
}

fn serial_received() -> bool {
    use x86_64::instructions::port::Port;

    let status: u8 = unsafe { Port::new(0x3FD).read() };
    status & 1 != 0
}

fn serial_byte_to_event(byte: u8) -> Option<KeyEvent> {
    match byte {
        b'\r' | b'\n' => Some(KeyEvent::Enter),
        0x08 | 0x7f => Some(KeyEvent::Backspace),
        b' '..=b'~' => Some(KeyEvent::Char(byte as char)),
        _ => None,
    }
}

/// Minimal scancode-set-1 → input events for keys a–z, 0–9, space, Enter, and Backspace.
fn scancode_to_event(scancode: u8) -> Option<KeyEvent> {
    use core::sync::atomic::{AtomicU8, Ordering};
    static SHIFT: AtomicU8 = AtomicU8::new(0);
    match scancode {
        0x2a | 0x36 => {
            SHIFT.fetch_or(if scancode == 0x2a { 1 } else { 2 }, Ordering::Relaxed);
            return None;
        }
        0xaa | 0xb6 => {
            SHIFT.fetch_and(if scancode == 0xaa { 2 } else { 1 }, Ordering::Relaxed);
            return None;
        }
        _ => {}
    }
    if scancode & 0x80 != 0 {
        return None;
    }
    let event = match scancode {
        0x47..=0x53 | 0x5b | 0x5c if crate::shell::desktop_active() => {
            KeyEvent::Navigation(scancode)
        }
        0x01 => KeyEvent::Escape,
        0x0d => KeyEvent::Char('='),
        0x27 => KeyEvent::Char(';'),
        0x33 => KeyEvent::Char(','),
        0x0F if crate::shell::desktop_active() => KeyEvent::Char('\t'),
        0x02..=0x0A => KeyEvent::Char((b'1' + (scancode - 0x02)) as char), // 1–9
        0x0B => KeyEvent::Char('0'),
        0x10 => KeyEvent::Char('q'),
        0x11 => KeyEvent::Char('w'),
        0x12 => KeyEvent::Char('e'),
        0x13 => KeyEvent::Char('r'),
        0x14 => KeyEvent::Char('t'),
        0x15 => KeyEvent::Char('y'),
        0x16 => KeyEvent::Char('u'),
        0x17 => KeyEvent::Char('i'),
        0x18 => KeyEvent::Char('o'),
        0x19 => KeyEvent::Char('p'),
        0x1E => KeyEvent::Char('a'),
        0x1F => KeyEvent::Char('s'),
        0x20 => KeyEvent::Char('d'),
        0x21 => KeyEvent::Char('f'),
        0x22 => KeyEvent::Char('g'),
        0x23 => KeyEvent::Char('h'),
        0x24 => KeyEvent::Char('j'),
        0x25 => KeyEvent::Char('k'),
        0x26 => KeyEvent::Char('l'),
        0x2C => KeyEvent::Char('z'),
        0x2D => KeyEvent::Char('x'),
        0x2E => KeyEvent::Char('c'),
        0x2F => KeyEvent::Char('v'),
        0x30 => KeyEvent::Char('b'),
        0x31 => KeyEvent::Char('n'),
        0x32 => KeyEvent::Char('m'),
        0x35 => KeyEvent::Char('/'),
        0x34 => KeyEvent::Char('.'),
        0x0C => KeyEvent::Char('-'),
        0x39 => KeyEvent::Char(' '),
        0x1C => KeyEvent::Enter,
        0x0E => KeyEvent::Backspace,
        _ => return None,
    };
    if SHIFT.load(Ordering::Relaxed) != 0 {
        if let KeyEvent::Char(c) = event {
            let normal = "1234567890-=;,./";
            let shifted = b"!@#$%^&*()_+:<>?";
            return Some(KeyEvent::Char(
                normal
                    .find(c)
                    .map_or(c.to_ascii_uppercase(), |i| shifted[i] as char),
            ));
        }
    }
    Some(event)
}
