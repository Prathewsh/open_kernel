# Open Os

Open Os is an experimental, gaming-focused operating system built around a Rust kernel and a custom UEFI bootloader. Its long-term goal is to run games natively with low latency, predictable performance and a small system footprint.

The design prioritizes efficient use of CPU time and memory, responsive input and minimal background activity. The aim is to leave more hardware resources available to games while keeping the system focused, understandable and free of unnecessary bundled software and services.

The current x86-64 prototype boots in QEMU with a graphical desktop, a command shell and persistent storage. The desktop runs in user mode and uses system calls for drawing and file operations. Native gaming, accelerated graphics and compatibility with existing game libraries remain development goals; they are not supported by the current build.

![Current Open Os desktop with Applications open, Files previewing a sample document and System behind it](desktop.png)

*Captured from the current QEMU build at 1920×1080 with a temporary sample disk.
The Browser screenshot uses clearly marked offline demonstration results.*

## Current status

| Area | Available now | Still planned |
| --- | --- | --- |
| Gaming | Kernel, desktop and executable-loading foundations | Native game runtime, audio, controller support and compatibility with existing game libraries |
| Graphics | Software GOP framebuffer, native-resolution text, HiDPI UI scaling and original wallpapers | GPU acceleration and runtime hardware mode switching |
| Desktop | Searchable Applications menu, movable/resizable windows, context menu and display controls | Multiple instances of each app |
| Drivers | Boot-time initialization, display-driver interface and read-only PCI discovery | Broad USB, storage, network and GPU driver support |
| Platforms | QEMU x86-64 PC testing; x86-64 UEFI boot path | Physical-PC validation and a native Apple Silicon port |

Performance goals are not benchmark results. The project does not yet claim
higher frame rates, lower latency or lower memory use than Windows or other
established operating systems.

## Recent updates

- Added a Manjaro-inspired Applications menu with live search, categories,
  keyboard navigation and application launching.
- Reduced the software cursor to 30×30 pixels and aligned its click hotspot.
- Added edge and corner resizing for all five desktop apps, content reflow,
  session-retained window sizes and subtle alpha-blended shadows.
- Changed UI rendering to draw geometry and text at framebuffer resolution,
  with font sizes selected for the physical scale. Added 200% HiDPI support.
- Added a desktop context menu with Refresh, Open Terminal, Display settings
  and Restore default display. Display settings include Back, Undo and Reset.
- Added firmware-supported hardware mode selection at boot, including 4K when
  the firmware offers it. Preserved the full-resolution wallpaper sources.
- Connected desktop rendering to the display-driver interface, corrected live
  display reporting and added PCI discovery with driver matching.
- Expanded QEMU checks for resizing, content preservation, shadow stability,
  display changes, HiDPI rendering and bridged PCI devices.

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

The launcher builds the kernel and bootloader, prepares a virtual FAT boot drive in `build/mnt`, and starts QEMU. Focus the QEMU window and press **1** for Desktop or **2** for the full-screen shell. Desktop starts after three seconds if you leave the menu alone. Press **3** at that menu to choose a firmware-supported hardware display resolution before booting.

The launcher provisions **512 MiB of guest RAM** and **64 MiB of VGA memory**
to allow testing higher display modes. These are development settings, not a
measured minimum memory requirement. The kernel's 256 KiB heap excludes the
kernel image, stacks, framebuffers and wallpaper allocations.

### Build outputs and boot assets

The UEFI boot volume in `build/mnt` contains:

```text
EFI/BOOT/BOOTX64.EFI   x86-64 UEFI bootloader
kernel.elf             Rust kernel and bundled programs
light.wall             Original light wallpaper in the boot texture format
dark.wall              Original dark wallpaper in the boot texture format
```

`./run.sh` stages these files automatically. [boot_assets.py](boot_assets.py)
builds the kernel and copies its matching wallpaper assets into a supplied boot
volume directory. For example, `python3 boot_assets.py build/mnt` stages the
kernel and wallpapers; it does not copy the UEFI executable or prepare a
bootable disk by itself. Rebuild the bootloader as well after changes to
[bootloader_api](bootloader_api/src/lib.rs).

**Keep `build/data.img` when cleaning build outputs.** The screenshots use sample files on a temporary disk. The launcher creates your disk on the first run and reuses it on later boots. Only files under `/disk` survive a restart.

## Desktop

The bootloader requests 1920×1080 and falls back to the firmware display mode. The desktop needs at least 600×480. The Manjaro-inspired desktop keeps the original wallpapers and uses dark controls and a compact bottom panel. The panel contains Applications, app switches, the wallpaper toggle and clock. Click **Dark mode** or **Light mode** to switch between the original wallpapers.

| Action | How to do it |
| --- | --- |
| Launch an app | Click **Applications** or press the Windows key, then select System, Files, Notes, Terminal or Browser. Type to search all apps by name or terms such as console, file manager or settings. Use Left/Right, Home/End, Backspace and Delete to edit the query. Up/Down selects a result; Enter launches it. Tab switches between results and categories. Click a category to browse it. Click outside, press the Windows key or press Esc to dismiss the menu. |
| Desktop shortcuts | With all windows hidden, click **File System** to open Files or **System** to inspect the running OS. |
| Switch windows | Click a visible part of a window, use its taskbar icon or press Tab to cycle through apps. |
| Move a window | Drag its title bar. Each app remembers its position for the desktop session. |
| Resize a window | Drag any edge or corner. Each app remembers its size. Files, Notes and Browser reflow; Terminal updates its columns and visible rows while retaining history and drafts. |
| Hide or restore | Click the active taskbar icon to hide the window. Click the icon again to bring it back. |
| Scroll | Roll the wheel over a scrollable window or pane. Keyboard focus stays where it is. |
| Display size and zoom | Right-click an empty area and choose **Display settings**. The native size is shown explicitly (normally **1920 x 1080**). Choose a desktop size or 100%, 125%, 150% or 200% zoom. **Undo** restores the previous choice, **Reset** restores native size at its recommended UI scale, and **Back** returns to the context menu. |
| Refresh desktop | Right-click an empty area and choose **Refresh**. This redraws the desktop without closing apps or changing display settings. |
| Restart or shut down | Save edits, open **Applications**, choose **Restart** or **Shut down**, then confirm. |

Desktop size and zoom apply immediately for the session and preserve open windows and drafts. These controls change logical layout coordinates. Shapes, text and wallpaper render directly into the native framebuffer; the desktop bitmap is not enlarged. 4K boots default to 200% UI scale, with 100% used below that threshold. The physical video mode is selected at boot, not changed by desktop scaling. Returning to the full-screen shell resets desktop scaling.

### Display resolution and HiDPI

- **Physical resolution:** press **3** in the UEFI boot menu and select a mode
  offered by the firmware. The default request is 1920×1080. Firmware mode
  changes happen before the kernel starts.
- **Desktop size and UI zoom:** use **right-click → Display settings** after
  booting. These change layout and scale, while the physical mode stays fixed.
  Unsupported combinations are disabled to keep at least a 600×480 workspace.
- **4K preview:** choose **3840×2160** in the boot menu when available. The
  desktop starts at **200%**, giving a 1920×1080 logical workspace with
  higher-resolution glyphs. Other common modes default to 100%.
- **Recovery:** Undo restores the previous setting; Reset and Restore default
  display return to the hardware mode's recommended scale. Esc from Display
  settings returns to the context menu; Esc again dismisses it.

QEMU window zoom is independent of guest UI zoom. Enlarging a 1080p VM window
cannot add text detail. Use the 4K/200% path to test HiDPI rendering, and see
[display quality and physical hardware](docs/hardware.md) for the remaining
platform requirements.

![Current Display settings showing hardware resolution, desktop size, UI zoom and recovery controls](display.png)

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

![Current text-only Browser displaying offline demonstration results](browser.png)

Start with `./run.sh`. Click **Applications → Browser**, click Browser on the taskbar or press **5** from System. Type a query in the search bar and press Enter or click **Search**. Click a result to open its reading view. Use **Back** and **Forward** for history, and the wheel or **Next** and **Previous** to scroll. Click the address field to replace its contents. You can also enter a full HTTPS URL.

The browser displays text and links in a graphical window. It keeps up to 12 history entries and shows a limited excerpt of long pages.

For optional shell access, try `web rust language` to search DuckDuckGo or `web https://example.org` to open a page. Follow a numbered link with `web 1`. Use `next` and `prev` to read more of the current page. Use `search 42` for a numeric query.

The browser uses a Python helper on the host over QEMU COM2. The helper sends searches to DuckDuckGo Lite and fetches public HTTPS pages over IPv4. It reads up to 512,000 bytes per page. Requests pause the shell until completion or timeout. Pages display as ASCII text without scripts, forms or images.

Use `download 2` for link 2 or `download https://example.org/program.exe` with a real EXE URL. The 24 KiB maximum and single RAM file keep downloads within the kernel heap budget. Run it with `run /home/download.exe`. Remove it with `rm /home/download.exe` before downloading another. Rebooting clears it.

The guest interprets a small subset of import-free x64 PE32+ programs. It supports 32-bit register moves, arithmetic, comparisons, short jumps and returning an exit code in EAX. Execution stops after 100,000 instructions. Windows APIs, memory operands, installers and typical Windows applications are unsupported. The bundled ELF allowlist still applies to native execution.

### Terminal

![Current Terminal on the original dark wallpaper showing system information, driver capabilities and sample disk files](terminal.png)

Open **Terminal** from Applications or the taskbar, or press **4** from System. At a 1920×1080 logical workspace the window opens with 120 columns and 30 rows. Drag its borders to change the visible rows and columns; the current terminal buffer supports up to 120 columns. Green toggles the taller layout. Red and yellow hide the window and preserve the session.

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

Save your work before leaving the desktop. With menus and dialogs closed, press **Esc** or type in the host serial terminal to switch to the full-screen shell. This ends the desktop session, including unsaved drafts, window positions and sizes. Type `desktop` to start a new session. The launcher records COM1 output in `serial.log`.

<details>
<summary>Full-screen shell in QEMU</summary>

![Current full-screen shell showing system information, registered drivers and detected PCI devices](qemu_window.png)

</details>

## How it works

The `no_std` kernel initializes the GDT, TSS, IDT, PIC, paging and a 256 KiB heap. Use `cpuid`, `meminfo`, `drivers`, `devices`, `gfxinfo` and `irqstat` to inspect the running system. Networking commands such as `ping`, `ifconfig` and `netstat` are simulations.

[The desktop](apps/desktop.c) manages overlapping windows within one ring-3 program. The kernel draws into a back buffer and copies the changed region to the UEFI framebuffer when the desktop yields. Ordinary Terminal typing updates only the input row. The PS/2 driver negotiates wheel support and also accepts standard three-byte mouse packets.

### Drivers and hardware discovery

The kernel initializes its registered drivers at boot. `drivers` lists their status;
`devices` (or `lspci`) lists detected PCI functions with bus addresses, vendor/device
IDs, class codes and matched drivers. Discovery follows the read-only configuration
access described in the [PCI reference](https://wiki.osdev.org/PCI), including
multifunction devices and firmware-configured secondary buses in segment zero.
The inventory is capped at 256 functions and reports when that limit is reached.

`gfxinfo` reports the native display, current desktop canvas, pixel format, stride,
back buffering and graphics capabilities. The GOP framebuffer driver uses the
firmware's real geometry. Drawing, text, wallpaper, presentation and desktop
scaling go through its `DisplayDriver` interface. This backend renders in software;
hardware acceleration and physical video-mode switching are reported as unsupported.

To add a built-in driver, implement `Driver` in [src/driver.rs](src/driver.rs),
register it with `DriverManager` before initialization, and implement `matches_pci`
for hardware that it actually manages. Display backends also implement
`DisplayDriver`. The GOP driver is associated with a PCI display function only
when a memory BAR base matches its framebuffer address. Unmatched devices show
`driver: none`; discovery does not load third-party drivers or enable the hardware.
USB endpoint enumeration, hotplug and PCIe ECAM access are not implemented.

### Text and rendering

The original wallpaper images are staged as `light.wall` and `dark.wall` by [boot_assets.py](boot_assets.py) and loaded by the bootloader into reserved pages. Normal boot preserves their full 1672 x 941 resolution. Wallpaper resizing uses filtered sampling; the smaller embedded images are only a fallback for incomplete boot volumes. UI text uses font atlases rasterized at 16, 20, 24 and 32 pixels (and matching heading sizes), selected for the physical pixel density. UI scaling preserves the wallpaper at physical display resolution.

The desktop uses [Ubuntu Light](assets/fonts/UFL.txt) for controls and [Hack](assets/fonts/Hack-Regular.txt) for fixed-width text, Terminal and the full-screen shell. The build rasterizes printable ASCII from `epaint_default_fonts` into antialiased masks. The kernel blends them into the display using integer arithmetic.

Development builds use Rust optimization level 2 with debug information; the C
desktop is compiled with Clang's `-Oz` size optimization. The build rejects a
bundled executable whose loadable segment exceeds the 32 KiB user-code limit.

The compositor tracks damaged regions for window updates, the panel and clock.
It restores the affected background, clips drawing to that region and repaints
intersecting windows in stacking order. Shadows blend over this reconstructed
background, preventing accumulation and trails. The file editor submits visible
lines in batches.

### Storage limits

The launcher attaches `build/data.img` as the primary IDE slave. The kernel writes through ATA PIO and flushes the drive cache. An absent or unrecognized volume leaves the RAM filesystem available without mounting `/disk`.

| Resource | Limit |
| --- | --- |
| Persistent volume | 32 entries shared by files and folders |
| File contents | 476 bytes per file |
| Name | 1–32 ASCII letters, digits, dots, underscores or hyphens. The names `.` and `..` are reserved. |
| Path relative to `/disk` | 255 bytes |

The disk format has no journal or crash recovery. Use **Applications → Shut down** before copying the disk image for backup.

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
| 4 | Logical desktop size | Returns width in the high 32 bits and height in the low 32 bits |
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
| 16 | Desktop display settings | RDI=0 returns native width/height; RDI=1 sets RSI packed width/height and RDX zoom percent (100, 125, 150 or 200). Returns -1 for unsupported settings. |
| 17 | Draw window shadow | RDI holds packed logical origin and RSI dimensions; blends a narrow translucent shadow into the back buffer. |
| 18 | Set drawing clip | RDI holds packed logical origin and RSI dimensions. Zero dimensions reset clipping. |

For call 6, the low 32 bits of R10 hold the color. The upper 32 bits hold the size and optional flags. Sizes 1–3 select fixed-width scales. Flag `0x100` selects proportional labels at size 1 or headings at size 2. Flag `0x200` centers the text on the supplied x coordinate.

Drawing coordinates are logical desktop pixels. The renderer maps them to the
native framebuffer; call 16 with RDI=0 reports the hardware dimensions.

Calls 11 through 18 are desktop-only. The desktop yields before the kernel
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

Run these commands from the repository root. The tests use headless QEMU and
temporary disk images, preserving `build/data.img`. Build both debug binaries
first; boot-asset staging also checks that the kernel build is current.

On Linux, set `OVMF_PATH` to your firmware file, for example
`export OVMF_PATH=/usr/share/OVMF/OVMF_CODE.fd`. Tests otherwise use the Homebrew
firmware path shown above. This environment override applies to the test scripts;
the launcher currently selects its firmware path in `run.sh`.

```sh
cargo build
(cd bootloader && cargo build --target x86_64-unknown-uefi)

python3 tests/manjaro_smoke.py
DISPLAY_TEST=1 python3 tests/manjaro_smoke.py
WINDOW_TEST=1 python3 tests/manjaro_smoke.py
HIDPI_TEST=1 python3 tests/manjaro_smoke.py
BOOT_RES_TEST=1 python3 tests/manjaro_smoke.py
python3 tests/drivers_smoke.py
python3 tests/scheduler_smoke.py
python3 tests/web_smoke.py
```

| Check | Coverage |
| --- | --- |
| `manjaro_smoke.py` | Applications search and editing, aliases, categories, navigation, launching, power cancellation and dismissal |
| `DISPLAY_TEST=1` | Context menu, Refresh, Back, Undo, Reset, explicit 1920×1080, zoom, scaled input and wallpaper stability |
| `WINDOW_TEST=1` | Resizing all five apps, edges/corners, minimum sizes, draft preservation, reflow and shadow stability |
| `HIDPI_TEST=1` | Real 3840×2160 firmware output, automatic 200% scale and a 1920×1080 logical workspace; configures extra guest RAM and VGA memory |
| `BOOT_RES_TEST=1` | Firmware mode selection and actual 1600×900 output |
| `drivers_smoke.py` | Driver initialization, capabilities, PCI matching, multifunction and secondary-bus discovery |
| `scheduler_smoke.py` | User programs, fault recovery, persistent data, scheduling, reboot and shutdown |
| `web_smoke.py` | Offline, deterministic search/download fixture and the limited PE interpreter |

`tests/desktop_smoke.py` retains scenarios for the earlier desktop layout.
Its coordinate-based checks, including `WORKSPACE_TEST` and `BROWSER_TEST`, need
updating before use with the current panel and menus. The live browser scenario
also depends on external network availability. Use the current checks above for
the updated desktop.

## Refreshing the screenshots

```sh
python3 tests/capture_screenshots.py
```

The capture script builds the current kernel and bootloader, starts headless
QEMU with a temporary sample disk, and replaces the five README PNGs with
lossless framebuffer captures. It leaves `build/data.img` untouched. Browser
content comes from an offline fixture; no external web requests are made.
Set `OVMF_PATH` if your firmware is outside the default Homebrew location.

## Physical hardware

The current build targets **x86-64 UEFI PCs**. Running it in QEMU on an M2 Mac
is PC emulation; native M2 boot requires an AArch64 and Apple Silicon platform
port. These graphics changes have been tested in QEMU, not on a physical PC or
native M2. See [hardware targets, display modes and remaining driver work](docs/hardware.md).

## Future work

- Native graphics acceleration, audio, controller input and game runtime support.
- CPU, memory and input-latency benchmarks to guide gaming optimizations.
- Preemptive scheduling with a separate kernel stack for each task.
- Concurrent user processes with independent address spaces and wait support.
- Multi-segment ELF loading and writable application data.
- Larger files and a higher entry limit on the persistent volume.
- Multiple instances of each desktop app.
- Full keyboard modifier tracking and line editing in the full-screen shell.
- A network device driver, packet transmission and sockets.
- Multicore startup and scheduler scaling.
