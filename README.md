# Open Os

Open Os is a **minimal operating system** for `x86_64` powered by `open_kernel`, a custom kernel built from scratch in Rust. It boots independently without Linux, Windows, or macOS underneath it.

A custom UEFI bootloader loads the kernel, which initializes hardware, sets up memory management, and starts a cooperative task scheduler. The graphical desktop runs in ring 3. The kernel handles PS/2 input, clipped framebuffer drawing and storage requests.

![Open Os desktop in QEMU showing the System window and dock](desktop.png)

## Try the desktop

Run `./run.sh` and focus the QEMU window. At the UEFI menu, press **1** for Desktop or **2** for Terminal. Desktop starts automatically after three seconds.

| Action | Control |
| --- | --- |
| Open System, Files, Notes or Terminal | Click the dock or press Tab to cycle |
| Preview a saved file | Open Files and click a name in `/disk` |
| Edit `/disk/note` | Open Notes, type, use Backspace to delete, then press Enter or click Save |
| Hide the current window | Click Close |
| Open a terminal window | Click Terminal in the dock or press 4 from System or Files |
| Switch to the full-screen shell | Press Esc or type in the host serial terminal |
| Return to the desktop | Type `desktop` at the shell prompt |

Save edits before switching to the full-screen shell. Notes accepts up to 476 bytes.
The desktop needs at least 600 by 480 pixels. It shows one window at a time.
System, Files, Notes and Terminal are views of a single user program. The kernel shell
remains available for diagnostics.

### Terminal

![Open Os terminal running sysinfo and a user program](terminal.png)

Type `help` to list commands. Try `sysinfo`, `ls /bin`, `cd /disk`, `pwd` and
`run /bin/hello`. The window uses the Open Os shell and its existing commands.
It supports up to 128 characters per command, 12 history entries and 96 rows
of scrollback. Switching views preserves your session and unsaved Notes text.

| Key or command | Action |
| --- | --- |
| Enter | Run the command |
| Up / Down | Recall commands |
| Left / Right, Home / End | Move the cursor |
| Backspace / Delete | Remove a character |
| Page Up / Page Down | Scroll through output |
| `clear` | Clear the window |
| `exit` | Hide the window and stay on the desktop |

Example `sysinfo` output

```text
    ___   _  __   root@open-os
   / _ \ | |/ /   OS:     Open Os
  | | | || ' /    Kernel: open_kernel 0.1.0
  | |_| || . \    Arch:   x86_64
   \___/ |_|\_\   Uptime: 165 ticks
                  Heap: 384 / 262144 B (261760 free)
                  Shell: custom (vfs enabled)
```

## What it does today

- Boots into a `#![no_std]`, `#![no_main]` kernel via a custom UEFI bootloader.
- Initializes core x86_64 architecture features: GDT, TSS, IDT, and PIC.
- Sets up virtual memory paging and a 256 KiB kernel heap with live heap usage diagnostics (`meminfo`).
- Uses a cooperative round-robin scheduler with dynamic task creation (`spawn`) and termination (`kill`).
- Handles timer, serial, PS/2 keyboard and PS/2 mouse interrupts.
- Features an in-memory RamFS Virtual File System (VFS) with support for files and directories (`ls`, `cat`, `touch`, `write`, `mkdir`, `rm`).
- Hardware CPUID detection for CPU vendor strings and system capabilities (`cpuid`).
- Hardware soft reset (`reboot`) and QEMU ACPI poweroff (`shutdown`).
- Interactive shell featuring custom prompt (`prompt`), VGA themes (`color`), ASCII matrix rain (`matrix`), basic calculator (`calc`), and guessing game (`guess`).
- Outputs to both the UEFI GOP framebuffer and a UART serial port simultaneously.

## User applications and persistent files

Open Terminal from the dock and try these commands.

```text
ls /bin
run /bin/hello
run /bin/ticks
write /disk/note hello from disk
run /bin/note
reboot
```

After the reboot, reopen Terminal and type `run /bin/note` again. It should still print
`hello from disk`. Use `ls /disk`, `cat /disk/note`, and `rm /disk/note`
to inspect or delete the file.

The launcher creates `build/data.img` once and attaches it as the primary IDE
slave. Keep that image when cleaning build outputs. Only `/disk` persists.
It holds 32 files of up to 476 bytes each in a single directory. Names can
contain up to 32 ASCII letters, digits, dots, underscores or hyphens.
Writes use ATA PIO and flush the drive cache. The format has no journal or
crash recovery. An absent or unrecognized volume leaves the RAM filesystem
available without mounting `/disk`.

### Process isolation

`build.rs` assembles the programs in `apps/` and links each as a separate
x86-64 ELF executable. The kernel bundles command-line programs in the RAM filesystem and loads the desktop ELF directly.
The loader accepts only the bundled binaries with a single read-only,
executable segment of at most 32 KiB. The desktop and command-line programs use separate 16 KiB
non-executable stacks with an unmapped guard page.

The shell waits for one foreground program at a time. It switches to a
separate page table with supervisor-only kernel mappings and enters ring 3.
The kernel clears the user pages between launches. Run `vmap` to inspect the
page table addresses. To test isolation, run `run /bin/fault`. Its attempt to
read the kernel image should print `run: user page fault` and return to the
shell. The exception coverage is limited and untrusted binaries are unsupported.

The desktop in `apps/desktop.c` returns to the scheduler after each event.
Its private stack retains the view and note buffer between events. The kernel
clears this memory when the desktop exits. The framebuffer stays supervisor-only.

### System calls

Programs use `int 0x80` with the call number in RAX. Calls return a result
in RAX or -1 on error. This ABI is specific to open_kernel.

| RAX | Operation | Arguments |
| --- | --- | --- |
| 0 | Exit | RDI holds the status |
| 1 | Write UTF-8 to the console | RDI points to text, RSI holds its byte length (up to 1024) |
| 2 | Read timer ticks | None |
| 3 | Read a file from /disk | RDI points to a filename, RSI holds its length, RDX points to a stack buffer, R10 holds its capacity |
| 4 | Display size | Returns width in the high 32 bits and height in the low 32 bits |
| 5 | Fill a rounded rectangle | RDI holds position, RSI dimensions, RDX RGB color and R10 radius |
| 6 | Draw text | RDI points to text, RSI gives length, RDX position and R10 scale and RGB color |
| 7 | Save a note | RDI points to text, RSI gives its length |
| 8 | Read clock | Returns minutes since midnight |
| 9 | Read heap usage | Returns bytes in use |
| 10 | List a disk entry | RDI holds the index, RDX points to the name buffer and R10 gives its capacity |
| 11 | Submit a desktop command | RDI points to ASCII input, RSI holds its length |
| 12 | Read terminal output | RDI holds the offset, RDX and R10 give the destination and capacity |
| 13 | Read the shell prompt | RDX and R10 give the destination and capacity |

The last three calls are desktop-only. The desktop yields before the kernel
executes a submitted command, so a command can launch another ring-3 program.

## Scheduling and input

The PIT drives a 100 Hz tick. The scheduler runs ready tasks in round-robin order
and halts the CPU when all tasks are waiting. Tasks share the kernel stack and
must return control voluntarily. The shell waits for keyboard or COM1 input.
Interrupt handlers enqueue up to 256 events. The shell handles echo and line
editing. When full, the queue drops new events and counts them in `irqstat`.

Try `spawn demo`, then run `ps` a few seconds apart. The worker wakes once
per second and its run count increases. Use `kill 2` to remove the first worker.
PID 1 is the protected shell. The eight slots support seven workers, and
replacement workers receive fresh PIDs.

## Building and running

### Prerequisites

```bash
rustup toolchain install nightly
rustup component add rust-src --toolchain nightly
rustup target add x86_64-unknown-uefi
```

Install Clang for the user programs and QEMU with OVMF firmware. Ensure `clang` is on your PATH.

- **macOS:** `brew install qemu llvm`
- **Linux:** `sudo apt install clang qemu-system-x86 ovmf`

### Build and Run

The simplest way to build the kernel, bootloader, and run the OS in QEMU is to use the provided `run.sh` script:

```bash
./run.sh
```

This script will automatically:
- Build the kernel and custom UEFI bootloader
- Create a virtual FAT directory under `build/mnt`
- Copy the compiled files into the virtual EFI system partition
- Start the OS in QEMU with an interactive COM1 terminal
- Mirror COM1 output into `serial.log`

Use the QEMU window for desktop input. Commands typed in the host terminal switch to the kernel shell.

### Integration tests

After building both debug binaries, run `python3 tests/desktop_smoke.py` to
check both boot modes, mouse selection, terminal history, launching programs
and retaining a Notes draft. The test compares QEMU screenshots to verify
scrollback, clearing the terminal and keeping output within the window. Run `python3 tests/scheduler_smoke.py` for kernel regressions.
The test uses a temporary volume across two QEMU sessions. It checks user
applications, fault recovery, persistent writes and deletion, scheduling,
reboot, and power off. Set `OVMF_PATH` to the firmware path if it differs
from the Homebrew default.

## Wishlist

### Completed

- [x] UEFI boot menu with desktop and full-screen shell options.
- [x] Cooperative round-robin scheduling, timer wakeups and CPU idle.
- [x] Ring-3 execution with supervisor-only kernel mappings and separate desktop and foreground program stacks.
- [x] System calls and a single-segment ELF loader for bundled programs.
- [x] RAM filesystem and a persistent flat `/disk` volume using ATA PIO.
- [x] Basic storage and display driver model with a `drivers` command.
- [x] PS/2 keyboard and mouse input, Shift and terminal navigation keys.
- [x] Graphical desktop with System, Files, Notes and Terminal views.
- [x] Windowed shell with line editing, history and scrollback.
- [x] Simulated network commands (`ifconfig`, `ping` and `netstat`).
- [x] QEMU reboot, shutdown and integration tests.

### Future work

- Preemptive scheduling with saved CPU state and a separate kernel stack for each task.
- Concurrent user processes with independent address spaces and wait support.
- Multi-segment ELF loading and writable application data.
- Larger persistent files and nested directories.
- Multiple independent desktop windows.
- Full keyboard modifier tracking and line editing in the full-screen shell.
- A network device driver, real packet transmission and sockets.
- Multicore startup and scheduler scaling.
