# Open Os

Open Os is an experimental, gaming-focused operating system built around a Rust kernel and a custom UEFI bootloader. Its long-term goal is to run games natively with low latency, predictable performance and a small system footprint.

The design prioritizes efficient use of CPU time and memory, responsive input and minimal background activity. The aim is to leave more hardware resources available to games while keeping the system focused, understandable and free of unnecessary bundled software and services.

The current x86-64 prototype boots in QEMU with a graphical desktop, a command shell and persistent storage. The desktop runs in user mode and uses system calls for drawing and file operations. Native gaming, accelerated graphics and compatibility with existing game libraries remain development goals; they are not supported by the current build.

![Current Open Os desktop with Applications open, Files previewing a sample document and System behind it](desktop.png)

*Captured from the current QEMU build at 1920×1080 with a temporary sample disk.
The Browser screenshot uses clearly marked offline demonstration results.*

## Development progress

| Subsystem | Progress |
| --- | --- |
| Storage & FS | `░░░░░░░░░░` 5% |
| Drivers & PCI | `░░░░░░░░░░` 1.6% |
| Graphics & HiDPI | `░░░░░░░░░░` 3% |
| Kernel & Boot | `█░░░░░░░░░` 10% |
| Native Gaming | `░░░░░░░░░░` 0.1% |
| Networking | `░░░░░░░░░░` 2% |
| Desktop UI | `░░░░░░░░░░` 0.2% |

## Documentation

- [Desktop guide](docs/desktop.md) — apps, Files, Notes, Browser, Terminal and full-screen shell
- [Accessibility](ACCESSIBILITY.md) — display scaling, HiDPI, fonts, keyboard navigation and pointer controls
- [Architecture](docs/architecture.md) — drivers, rendering, storage limits, process isolation, syscalls and scheduling
- [Testing and screenshots](docs/testing.md) — QEMU integration tests and refreshing screenshots
- [Hardware targets](docs/hardware.md) — display quality, physical hardware and remaining driver work

## Current status

| Area | Available now | Still planned |
| --- | --- | --- |
| Gaming | Kernel, desktop and executable-loading foundations | Native game runtime, audio, controller support and compatibility with existing game libraries |
| Graphics | Software GOP framebuffer, native-resolution text, HiDPI UI scaling and original wallpapers | GPU acceleration and runtime hardware mode switching |
| Desktop | Searchable Applications menu, movable/resizable windows, context menu and display controls | Multiple instances of each app |
| Drivers | Boot-time initialization, display-driver interface and read-only PCI discovery | Broad USB, storage, network and GPU driver support |
| Platforms | QEMU x86-64 PC testing; x86-64 UEFI boot path | Physical-PC validation and a native Apple Silicon port |

Performance goals are not benchmark results. The project does not yet claim higher frame rates, lower latency or lower memory use than Windows or other established operating systems.

## Recent updates

- Added a Manjaro-inspired Applications menu with live search, categories, keyboard navigation and application launching.
- Reduced the software cursor to 30×30 pixels and aligned its click hotspot.
- Added edge and corner resizing for all five desktop apps, content reflow, session-retained window sizes and subtle alpha-blended shadows.
- Changed UI rendering to draw geometry and text at framebuffer resolution, with font sizes selected for the physical scale. Added 200% HiDPI support.
- Added a desktop context menu with Refresh, Open Terminal, Display settings and Restore default display. Display settings include Back, Undo and Reset.
- Added firmware-supported hardware mode selection at boot, including 4K when the firmware offers it. Preserved the full-resolution wallpaper sources.
- Connected desktop rendering to the display-driver interface, corrected live display reporting and added PCI discovery with driver matching.
- Expanded QEMU checks for resizing, content preservation, shadow stability, display changes, HiDPI rendering and bridged PCI devices.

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

The launcher provisions **512 MiB of guest RAM** and **64 MiB of VGA memory** to allow testing higher display modes. These are development settings, not a measured minimum memory requirement. The kernel's 256 KiB heap excludes the kernel image, stacks, framebuffers and wallpaper allocations.

### Build outputs and boot assets

The UEFI boot volume in `build/mnt` contains:

```text
EFI/BOOT/BOOTX64.EFI   x86-64 UEFI bootloader
kernel.elf             Rust kernel and bundled programs
light.wall             Original light wallpaper in the boot texture format
dark.wall              Original dark wallpaper in the boot texture format
```

`./run.sh` stages these files automatically. [boot_assets.py](boot_assets.py) builds the kernel and copies its matching wallpaper assets into a supplied boot volume directory. For example, `python3 boot_assets.py build/mnt` stages the kernel and wallpapers; it does not copy the UEFI executable or prepare a bootable disk by itself. Rebuild the bootloader as well after changes to [bootloader_api](bootloader_api/src/lib.rs).

**Keep `build/data.img` when cleaning build outputs.** The screenshots use sample files on a temporary disk. The launcher creates your disk on the first run and reuses it on later boots. Only files under `/disk` survive a restart.

## Physical hardware

The current build targets **x86-64 UEFI PCs**. Running it in QEMU on an M2 Mac is PC emulation; native M2 boot requires an AArch64 and Apple Silicon platform port. These graphics changes have been tested in QEMU, not on a physical PC or native M2. See [hardware targets, display modes and remaining driver work](docs/hardware.md).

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
