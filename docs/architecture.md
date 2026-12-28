# Architecture

The `no_std` kernel initializes the GDT, TSS, IDT, PIC, paging and a 256 KiB heap. Use `cpuid`, `meminfo`, `drivers`, `devices`, `gfxinfo` and `irqstat` to inspect the running system. Networking commands such as `ping`, `ifconfig` and `netstat` are simulations.

[The desktop](../apps/desktop.c) manages overlapping windows within one ring-3 program. The kernel draws into a back buffer and copies the changed region to the UEFI framebuffer when the desktop yields. Ordinary Terminal typing updates only the input row. The PS/2 driver negotiates wheel support and also accepts standard three-byte mouse packets.

## Drivers and hardware discovery

The kernel initializes its registered drivers at boot. `drivers` lists their status; `devices` (or `lspci`) lists detected PCI functions with bus addresses, vendor/device IDs, class codes and matched drivers. Discovery follows the read-only configuration access described in the [PCI reference](https://wiki.osdev.org/PCI), including multifunction devices and firmware-configured secondary buses in segment zero. The inventory is capped at 256 functions and reports when that limit is reached.

`gfxinfo` reports the native display, current desktop canvas, pixel format, stride, back buffering and graphics capabilities. The GOP framebuffer driver uses the firmware's real geometry. Drawing, text, wallpaper, presentation and desktop scaling go through its `DisplayDriver` interface. This backend renders in software; hardware acceleration and physical video-mode switching are reported as unsupported.

To add a built-in driver, implement `Driver` in [src/driver.rs](../src/driver.rs), register it with `DriverManager` before initialization, and implement `matches_pci` for hardware that it actually manages. Display backends also implement `DisplayDriver`. The GOP driver is associated with a PCI display function only when a memory BAR base matches its framebuffer address. Unmatched devices show `driver: none`; discovery does not load third-party drivers or enable the hardware. USB endpoint enumeration, hotplug and PCIe ECAM access are not implemented.

## Text and rendering

The original wallpaper images are staged as `light.wall` and `dark.wall` by [boot_assets.py](../boot_assets.py) and loaded by the bootloader into reserved pages. Normal boot preserves their full 1672 x 941 resolution. Wallpaper resizing uses filtered sampling; the smaller embedded images are only a fallback for incomplete boot volumes. UI text uses font atlases rasterized at 16, 20, 24 and 32 pixels (and matching heading sizes), selected for the physical pixel density. UI scaling preserves the wallpaper at physical display resolution.

The desktop uses [Ubuntu Light](../assets/fonts/UFL.txt) for controls and [Hack](../assets/fonts/Hack-Regular.txt) for fixed-width text, Terminal and the full-screen shell. The build rasterizes printable ASCII from `epaint_default_fonts` into antialiased masks. The kernel blends them into the display using integer arithmetic.

Development builds use Rust optimization level 2 with debug information; the C desktop is compiled with Clang's `-Oz` size optimization. The build rejects a bundled executable whose loadable segment exceeds the 32 KiB user-code limit.

The compositor tracks damaged regions for window updates, the panel and clock. It restores the affected background, clips drawing to that region and repaints intersecting windows in stacking order. Shadows blend over this reconstructed background, preventing accumulation and trails. The file editor submits visible lines in batches.

## Storage limits

The launcher attaches `build/data.img` as the primary IDE slave. The kernel writes through ATA PIO and flushes the drive cache. An absent or unrecognized volume leaves the RAM filesystem available without mounting `/disk`.

| Resource | Limit |
| --- | --- |
| Persistent volume | 32 entries shared by files and folders |
| File contents | 476 bytes per file |
| Name | 1–32 ASCII letters, digits, dots, underscores or hyphens. The names `.` and `..` are reserved. |
| Path relative to `/disk` | 255 bytes |

The disk format has no journal or crash recovery. Use **Applications → Shut down** before copying the disk image for backup.

## Process isolation

[`build.rs`](../build.rs) compiles the C desktop and assembly programs in [`apps/`](../apps/) and links each as a separate x86-64 ELF executable. The kernel bundles command-line programs in the RAM filesystem and loads the desktop ELF directly. The loader accepts only the bundled binaries with a single read-only, executable segment of at most 32 KiB. The desktop and command-line programs use separate 32 KiB non-executable stacks with an unmapped guard page.

The shell waits for one foreground program at a time. It switches to a separate page table with supervisor-only kernel mappings and enters ring 3. The kernel clears the user pages between launches. Run `vmap` to inspect the page table addresses. To test isolation, run `run /bin/fault`. Its attempt to read the kernel image should print `run: user page fault` and return to the shell. The exception coverage is limited and untrusted binaries are unsupported.

The desktop returns to the scheduler after each event. Its private stack retains window positions, drafts and Terminal history between events. The kernel clears this memory when the desktop exits. The framebuffer stays supervisor-only.

## System calls

Programs use `int 0x80` with the call number in RAX. Calls return a result in RAX or -1 on error. This ABI is specific to open_kernel.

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

Drawing coordinates are logical desktop pixels. The renderer maps them to the native framebuffer; call 16 with RDI=0 reports the hardware dimensions.

Calls 11 through 18 are desktop-only. The desktop yields before the kernel executes a submitted command, so a command can launch another ring-3 program.

## Scheduling and input

The PIT drives a 100 Hz tick. The scheduler runs ready tasks in round-robin order and halts the CPU when all tasks are waiting. Tasks share the kernel stack and must return control voluntarily. The shell waits for keyboard or COM1 input. Interrupt handlers enqueue up to 256 events. The shell handles echo and line editing. When full, the queue drops new events and counts them in `irqstat`.

Try `spawn demo`, then run `ps` a few seconds apart. The worker wakes once per second and its run count increases. Use `kill` with the PID shown by `ps` to remove the worker. PID 1 is the protected shell. The eight slots support seven workers, and replacement workers receive fresh PIDs.
