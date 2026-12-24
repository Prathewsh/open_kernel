# Open Os

Open Os is a small x86-64 operating system built around a Rust kernel and a custom UEFI bootloader. It boots in QEMU with a graphical desktop, a command shell and a persistent disk. The desktop runs in user mode and uses system calls for drawing and file operations.

![Open Os desktop with Start open, Files previewing a document and System behind it](desktop.png)

## Quick start

Install Rust through rustup, then run these commands from the repository root.

```sh
rustup toolchain install nightly
rustup component add rust-src --toolchain nightly
rustup target add x86_64-unknown-uefi --toolchain nightly
```

Install Python 3.9+, Clang, QEMU and OVMF. The launcher checks the firmware paths below.

| Host | Install | Firmware |
| --- | --- | --- |
| macOS with Homebrew | `brew install qemu llvm` | `/opt/homebrew/share/qemu/edk2-x86_64-code.fd` |
| Debian or Ubuntu | `sudo apt install clang qemu-system-x86 ovmf` | `/usr/share/OVMF/OVMF_CODE.fd` |

Make sure `clang` and `qemu-system-x86_64` are on your PATH. If your firmware is elsewhere, update the path in [run.sh](run.sh).

```sh
./run.sh
```

The launcher builds the kernel and bootloader, prepares a virtual FAT boot drive in `build/mnt`, and starts QEMU. Focus the QEMU window and press **1** for Desktop or **2** for the full-screen shell. Desktop starts after three seconds if you leave the menu alone.

**Keep `build/data.img` when cleaning build outputs.** The screenshots use sample files on a temporary disk. The launcher creates your disk on the first run and reuses it on later boots. Only files under `/disk` survive a restart.

## Desktop

The bootloader requests 1920×1080 and falls back to the firmware display mode. The desktop needs at least 600×480. The top bar shows the active app, wallpaper switch and clock. Click **Dark mode** or **Light mode** to change the wallpaper.

| Action | How to do it |
| --- | --- |
| Launch an app | Click **Start** or press the Windows key, then select System, Files, Notes, Terminal or Browser. Press Esc to dismiss Start. |
| Switch windows | Click a visible part of a window, use its taskbar icon or press Tab to cycle through apps. |
| Move a window | Drag its title bar. Each app remembers its position for the desktop session. |
| Hide or restore | Click the active taskbar icon to hide the window. Click the icon again to bring it back. |
| Scroll | Roll the wheel over a scrollable window or pane. Keyboard focus stays where it is. |
| Restart or shut down | Save edits, open **Start**, choose **Restart** or **Shut down**, then confirm. |

### Files and Notes

**Files** opens at `/disk`. Try creating a document and reading it from Terminal.

1. Click **Folder +**, type `docs` and press Enter. Select the folder and click **Open**.
2. Click **File +**, type `hello.txt` and press Enter. Select the new file and press Enter to edit it.
3. Type a message and click **Save**. In the editor, Enter inserts a line break and Esc discards the edit.
4. Open **Terminal** and run `cat /disk/docs/hello.txt`. Try the same command after a restart to check persistence.

Select an item to preview or rename it. **Up** or Backspace goes to the parent folder. The directory list, preview and text editor scroll independently under the pointer.

Use **Cut** to move a file or folder, or **Copy** to duplicate a file. Open the destination and choose **Paste**. You can change the name before confirming. Paste refuses to overwrite an existing item. **Delete** asks for confirmation and only removes empty folders or individual files.

**Notes** is a shortcut to `/disk/note`. Type a note and press Enter or click **Save**. Enter `run /bin/note` in Terminal to read it.

### DuckDuckGo and EXE downloads

![Desktop Browser showing live DuckDuckGo search results](browser.png)

Start with `./run.sh`. Click **Start → Browser**, click the globe on the taskbar or press **5** from System. Type a query in the search bar and press Enter or click **Search**. Click a result to open its reading view. Use **Back** and **Forward** for history, and the wheel or **Next** and **Previous** to scroll. Click the address field to replace its contents. You can also enter a full HTTPS URL.

The browser displays text and links in a graphical window. It keeps up to 12 history entries and shows a limited excerpt of long pages.

For optional shell access, try `web rust language` to search DuckDuckGo or `web https://example.org` to open a page. Follow a numbered link with `web 1`. Use `next` and `prev` to read more of the current page. Use `search 42` for a numeric query.

The browser uses a Python helper on the host over QEMU COM2. The helper sends searches to DuckDuckGo Lite and fetches public HTTPS pages over IPv4. It reads up to 512,000 bytes per page. Requests pause the shell until completion or timeout. Pages display as ASCII text without scripts, forms or images.

Use `download 2` for link 2 or `download https://example.org/program.exe` with a real EXE URL. The 24 KiB maximum and single RAM file keep downloads within the kernel heap budget. Run it with `run /home/download.exe`. Remove it with `rm /home/download.exe` before downloading another. Rebooting clears it.

The guest interprets a small subset of import-free x64 PE32+ programs. It supports 32-bit register moves, arithmetic, comparisons, short jumps and returning an exit code in EAX. Execution stops after 100,000 instructions. Windows APIs, memory operands, installers and typical Windows applications are unsupported. The bundled ELF allowlist still applies to native execution.

### Terminal

![Terminal on the dark wallpaper showing system information, bundled programs and a saved file](terminal.png)

Open **Terminal** from Start or the taskbar, or press **4** from System. At 1920×1080 the window opens with 120 columns and 30 rows. Green toggles extra rows. Red and yellow hide the window and preserve the session.

| Control | Action |
| --- | --- |
| Enter | Run a command of up to 128 characters |
| Up / Down | Recall the last 12 commands |
| Left / Right, Home / End | Move the text cursor |
| Backspace / Delete | Remove a character |
| Mouse wheel | Scroll three output rows per tick |
| Page Up / Page Down | Page through up to 96 rows of scrollback |
| `clear` | Clear the window and scrollback |
| `exit` | Hide Terminal and stay on the desktop |

Try `help` for the command list, `sysinfo` for the system summary or `ls /bin` to see bundled programs. Use `run /bin/hello` to launch a user program and `run /bin/ticks` to read the timer.

### Full-screen shell

Save your work before leaving the desktop. With menus and dialogs closed, press **Esc** or type in the host serial terminal to switch to the full-screen shell. This ends the desktop session, including unsaved drafts and window positions. Type `desktop` to start a new session. The launcher records COM1 output in `serial.log`.

<details>
<summary>Full-screen shell in QEMU</summary>

![Open Os full-screen shell showing commands and their output](qemu_window.png)

</details>

## How it works

The `no_std` kernel initializes the GDT, TSS, IDT, PIC, paging and a 256 KiB heap. Use `cpuid`, `meminfo`, `drivers` and `irqstat` to inspect the running system. Networking commands such as `ping`, `ifconfig` and `netstat` are simulations.

[The desktop](apps/desktop.c) manages overlapping windows within one ring-3 program. The kernel draws into a back buffer and copies the changed region to the UEFI framebuffer when the desktop yields. Ordinary Terminal typing updates only the input row. The PS/2 driver negotiates wheel support and also accepts standard three-byte mouse packets.

### Text and rendering

The desktop uses [Ubuntu Light](assets/fonts/UFL.txt) for controls and [Hack](assets/fonts/Hack-Regular.txt) for fixed-width text, Terminal and the full-screen shell. The build rasterizes printable ASCII from `epaint_default_fonts` into antialiased masks. The kernel blends them into the display using integer arithmetic.

Development builds use Rust optimization level 2 with debug information. The desktop tracks separate damage rectangles for updates such as a window, the taskbar and the clock. During a drag, fully covered windows skip drawing. The file editor submits visible lines in batches.

### Storage limits

The launcher attaches `build/data.img` as the primary IDE slave. The kernel writes through ATA PIO and flushes the drive cache. An absent or unrecognized volume leaves the RAM filesystem available without mounting `/disk`.

| Resource | Limit |
| --- | --- |
| Persistent volume | 32 entries shared by files and folders |
| File contents | 476 bytes per file |
| Name | 1–32 ASCII letters, digits, dots, underscores or hyphens. The names `.` and `..` are reserved. |
| Path relative to `/disk` | 255 bytes |

The disk format has no journal or crash recovery. Use **Start → Shut down** before copying the disk image for backup.

### Process isolation

[`build.rs`](build.rs) compiles the C desktop and assembly programs in [`apps/`](apps/) and links each as a separate
x86-64 ELF executable. The kernel bundles command-line programs in the RAM filesystem and loads the desktop ELF directly.
The loader accepts only the bundled binaries with a single read-only,
executable segment of at most 32 KiB. The desktop and command-line programs use separate 32 KiB
non-executable stacks with an unmapped guard page.

The shell waits for one foreground program at a time. It switches to a
separate page table with supervisor-only kernel mappings and enters ring 3.
The kernel clears the user pages between launches. Run `vmap` to inspect the
page table addresses. To test isolation, run `run /bin/fault`. Its attempt to
read the kernel image should print `run: user page fault` and return to the
shell. The exception coverage is limited and untrusted binaries are unsupported.

The desktop returns to the scheduler after each event. Its private stack retains window positions, drafts and Terminal history between events. The kernel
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
| 6 | Draw text | RDI points to text, RSI gives length, RDX position and R10 text style and RGB color |
| 7 | Save a note | RDI points to text, RSI gives its length |
| 8 | Read clock | Returns minutes since midnight |
| 9 | Read heap usage | Returns bytes in use |
| 10 | List a disk entry | RDI holds the index, RDX points to the name buffer and R10 gives its capacity |
| 11 | Submit a desktop command | RDI points to ASCII input, RSI holds its length |
| 12 | Read terminal output | RDI holds the offset, RDX and R10 give the destination and capacity |
| 13 | Read the shell prompt | RDX and R10 give the destination and capacity |
| 14 | Restore desktop wallpaper | RDI selects light (0) or dark (1), RSI and RDX specify origin and size. Zero size fills the display. |
| 15 | Manage files and folders in /disk | RDI selects the operation, RSI gives the index or length, RDX points to a 732-byte stack request and R10 holds its size. |

For call 6, the low 32 bits of R10 hold the color. The upper 32 bits hold the size and optional flags. Sizes 1–3 select fixed-width scales. Flag `0x100` selects proportional labels at size 1 or headings at size 2. Flag `0x200` centers the text on the supplied x coordinate.

Calls 11 through 15 are desktop-only. The desktop yields before the kernel
executes a submitted command, so a command can launch another ring-3 program.

### Scheduling and input

The PIT drives a 100 Hz tick. The scheduler runs ready tasks in round-robin order
and halts the CPU when all tasks are waiting. Tasks share the kernel stack and
must return control voluntarily. The shell waits for keyboard or COM1 input.
Interrupt handlers enqueue up to 256 events. The shell handles echo and line
editing. When full, the queue drops new events and counts them in `irqstat`.

Try `spawn demo`, then run `ps` a few seconds apart. The worker wakes once
per second and its run count increases. Use `kill` with the PID shown by `ps` to remove the worker.
PID 1 is the protected shell. The eight slots support seven workers, and
replacement workers receive fresh PIDs.

## Integration tests

The Python 3 tests run QEMU without a display and use temporary disk images. Build both debug binaries first. On Linux, set `OVMF_PATH` to your firmware file, for example `export OVMF_PATH=/usr/share/OVMF/OVMF_CODE.fd`. The tests default to the Homebrew path on macOS.

```sh
cargo build
(cd bootloader && cargo build --target x86_64-unknown-uefi)
python3 tests/desktop_smoke.py
WORKSPACE_TEST=1 python3 tests/desktop_smoke.py
python3 tests/scheduler_smoke.py
python3 tests/web_smoke.py
BROWSER_TEST=1 python3 tests/desktop_smoke.py  # live DuckDuckGo and first result
```

| Test | Coverage |
| --- | --- |
| Desktop | Both boot modes, 1920×1080 output, wallpaper switching, dragging, mouse-wheel scrolling in Files and Terminal, command history, program launches and Notes drafts |
| Desktop with `WORKSPACE_TEST=1` | Start menu, file and folder operations, restart, reading saved data after reboot and shutdown |
| Scheduler | User programs, fault recovery, disk persistence, task scheduling, reboot and poweroff |

## Future work

- Preemptive scheduling with a separate kernel stack for each task.
- Concurrent user processes with independent address spaces and wait support.
- Multi-segment ELF loading and writable application data.
- Larger files and a higher entry limit on the persistent volume.
- Resizable windows and multiple instances of each app.
- Full keyboard modifier tracking and line editing in the full-screen shell.
- A network device driver, packet transmission and sockets.
- Multicore startup and scheduler scaling.
