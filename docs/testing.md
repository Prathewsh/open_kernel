# Testing and Screenshots

## Integration tests

Run these commands from the repository root. The tests use headless QEMU and temporary disk images, preserving `build/data.img`. Build both debug binaries first; boot-asset staging also checks that the kernel build is current.

On Linux, set `OVMF_PATH` to your firmware file, for example `export OVMF_PATH=/usr/share/OVMF/OVMF_CODE.fd`. Tests otherwise use the Homebrew firmware path shown in the README. This environment override applies to the test scripts; the launcher currently selects its firmware path in [run.sh](../run.sh).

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

`tests/desktop_smoke.py` retains scenarios for the earlier desktop layout. Its coordinate-based checks, including `WORKSPACE_TEST` and `BROWSER_TEST`, need updating before use with the current panel and menus. The live browser scenario also depends on external network availability. Use the current checks above for the updated desktop.

## Refreshing the screenshots

```sh
python3 tests/capture_screenshots.py
```

The capture script builds the current kernel and bootloader, starts headless QEMU with a temporary sample disk, and replaces the five README PNGs with lossless framebuffer captures. It leaves `build/data.img` untouched. Browser content comes from an offline fixture; no external web requests are made. Set `OVMF_PATH` if your firmware is outside the default Homebrew location.
