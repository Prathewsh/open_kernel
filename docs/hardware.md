# Hardware targets

Open Os currently builds an **x86-64 kernel and x86-64 UEFI bootloader**.
QEMU on an Apple Silicon Mac emulates that PC; it does not turn the kernel
into an ARM64 kernel or expose the Apple GPU as the guest's display device.
See the [QEMU emulation overview](https://www.qemu.org/docs/master/about/emulation.html).

| Target | Current status |
| --- | --- |
| QEMU x86-64 PC | Boot, framebuffer graphics, input, display settings and PCI discovery tested. |
| Intel/AMD x86-64 UEFI PC | Intended physical target. GOP framebuffer boot path exists, but these changes have only been tested in QEMU. |
| Native Apple M2 | Not implemented. Requires an ARM64 kernel and Apple Silicon platform support. |

## Display quality and resolution

The firmware chooses the physical display mode before the kernel starts.
The default request is **1920 x 1080**. Choose **3 — Hardware display resolution**
at the initial boot menu to select a mode actually offered by GOP, then choose
its number. Supported candidates include 1920 x 1080, 2560 x 1440, 3840 x 2160,
1600 x 900, 1280 x 720, 1024 x 768 and the firmware's current mode.
Only modes reported by that machine are shown. This path uses standard UEFI
GOP, rather than a QEMU-specific mode-setting register.

Once the kernel runs, the current software framebuffer backend cannot change
the physical video mode. Right-click **Display settings** therefore labels the
controls as **Desktop size (scaled)** and reports the hardware mode separately.
UI elements and glyphs are rasterized directly at the physical display scale.
4K boots default to **200% zoom**, producing a 1920 x 1080 logical workspace
with higher-resolution text. Other modes start at 100%. **Undo** restores the
previous desktop setting; **Reset** restores native size and its recommended scale.
**Back** returns to the context menu. **Refresh** redraws without changing apps.

The original 1672 x 941 wallpapers are loaded from `light.wall` and `dark.wall`
into firmware-allocated pages. They are not reduced to 960 x 540 in the normal
boot path. The build still embeds a small fallback if those files are missing.
A filtered sampler smooths wallpaper resizing. UI zoom changes drawing geometry
and selects physical-size font atlases instead of stretching a completed bitmap.
This preserves existing detail; it cannot add detail beyond the source images.
QEMU can also resize its window independently of the guest. Disable **Zoom To Fit**
for an unscaled preview; the Cocoa backend documents this as `zoom-to-fit=off`
in the [QEMU display options](https://www.qemu.org/docs/master/system/invocation.html).
Guest UI zoom and host window zoom are separate settings.

The [UEFI GOP specification](https://uefi.org/specs/UEFI/2.10/12_Protocols_Console_Support.html)
describes the firmware's supported modes and mode-setting service. The QEMU launcher reserves 64 MiB of VGA memory and 512 MiB of guest RAM so
firmware can expose 4K modes. Choose **3** at boot, then **3840 x 2160**, to test
the HiDPI path. A future
native GPU driver is needed for physical mode changes after firmware handoff,
hardware acceleration and more complete monitor handling.

## Physical-PC gaps

Graphics output alone does not provide complete PC hardware support. Current
input is PS/2, storage is legacy ATA PIO, and shutdown targets QEMU's PIIX4
controller. USB/xHCI input, AHCI/NVMe storage and general ACPI power management
are still needed for broad modern-PC support. PCI detection identifies devices;
it does not implement their drivers. The current browser's host serial helper
also does not provide a physical network adapter driver.

## Native Apple Silicon path

The M2 target needs a separate AArch64 platform implementation: boot entry,
exception handling, MMU mappings, context switching, timers, interrupt controller,
input and storage drivers. The framebuffer renderer, desktop UI and assets can
be reused after the platform supplies an appropriate framebuffer and input ABI.
An ARM instruction target alone is not sufficient.

Apple Silicon can provide a more standard AArch64 boot environment through
m1n1 and U-Boot. Follow the [Asahi OS interoperability requirements](https://asahilinux.org/docs/platform/open-os-interop/)
and [U-Boot's Apple Silicon platform documentation](https://docs.u-boot.org/en/latest/board/apple/m1.html)
when designing that port. No Apple boot configuration, partitions or firmware
were changed as part of this work.
