"""Boot the themed desktop and exercise launcher search and Terminal in QEMU."""
import os
import re
from pathlib import Path
import shutil
import subprocess
import tempfile
import time


import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from boot_assets import copy_wallpapers


def boot(root, terminal, workspace=False):
    log = root / "serial"
    log.write_bytes(b"")
    firmware = os.environ.get("OVMF_PATH", "/opt/homebrew/share/qemu/edk2-x86_64-code.fd")
    args = [
        "qemu-system-x86_64", "-display", "none", "-monitor", "stdio",
        "-drive", f"if=pflash,format=raw,readonly=on,file={firmware}",
        "-drive", f"format=raw,file=fat:rw:{root / 'boot'}",
        "-drive", f"if=ide,index=1,format=raw,file={root / 'data.img'}",
        "-serial", f"file:{log}", "-machine", "pc", "-no-reboot",
    ]
    if os.environ.get("HIDPI_TEST"):
        args.extend(["-m", "512M", "-vga", "std", "-global", "VGA.vgamem_mb=64"])
    with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL) as vm:
        def wait_for(marker, start=0):
            deadline = time.monotonic() + 35
            while time.monotonic() < deadline and vm.poll() is None:
                if marker in log.read_bytes()[start:]:
                    return
                time.sleep(.1)
            raise AssertionError(log.read_bytes()[-800:])

        def send(command):
            vm.stdin.write((command + "\n").encode())
            vm.stdin.flush()
            time.sleep(.18)

        def type_keys(keys):
            for key in keys:
                send("sendkey " + key)

        try:
            wait_for(b"Starting Desktop")
            if os.environ.get("BOOT_RES_TEST") or os.environ.get("HIDPI_TEST"):
                send("sendkey 3")
                wait_for(b"Hardware display resolution (firmware-supported modes)")
                mode_pattern = rb"\[(\d)\] 3840 x 2160" if os.environ.get("HIDPI_TEST") else rb"\[(\d)\] 1600 x 900"
                mode = re.search(mode_pattern, log.read_bytes())
                assert mode, log.read_bytes()[-2000:]
                send("sendkey " + mode[1].decode())
            if terminal:
                send("sendkey 2")
            wait_for(b"root:/> ")
            marker = b"desktop ready (ring 3)"
            if terminal:
                assert marker not in log.read_bytes()
                type_keys([*"desktop", "ret"])
                wait_for(marker)
                return
            assert marker in log.read_bytes(), log.read_bytes()[-4000:]
            screen = root / "screen.ppm"

            def screenshot():
                # HMP writes the header and pixels asynchronously. Wait for
                # this specific frame instead of reading a partial file.
                screen.unlink(missing_ok=True)
                send(f"screendump {screen}")
                deadline = time.monotonic() + 10
                while time.monotonic() < deadline:
                    if screen.exists():
                        parts = screen.read_bytes().split(b"\n", 3)
                        if len(parts) == 4:
                            magic, size, depth, pixels = parts
                            assert magic == b"P6" and depth == b"255"
                            w, h = map(int, size.split())
                            if len(pixels) == w * h * 3:
                                return w, h, pixels
                    time.sleep(.05)
                raise TimeoutError("QEMU did not finish the screenshot")

            width, height, initial = screenshot()
            assert b"[graphics] wallpaper source: 1672x941" in log.read_bytes(), log.read_bytes()[-2000:]
            if os.environ.get("HIDPI_TEST"):
                assert (width, height) == (3840, 2160), (width, height)
                wait_for(b"desktop 3840x2160, zoom 200%, canvas 1920x1080")
                type_keys(["4", *"gfxinfo", "ret"])
                wait_for(b"Native display: 3840x2160")
                wait_for(b"Desktop canvas: 1920x1080")
                if os.environ.get("TEXT_SCREEN"):
                    screenshot()
                    shutil.copy(screen, os.environ["TEXT_SCREEN"])
                assert b"KERNEL PANIC" not in log.read_bytes()
                print("4K hardware scanout and native-resolution 200% text rendering passed")
                return
            if os.environ.get("BOOT_RES_TEST"):
                assert (width, height) == (1600, 900), (width, height)
                type_keys(["4", *"gfxinfo", "ret"])
                wait_for(b"Native display: 1600x900")
                print("Firmware hardware-mode selection at 1600x900 passed")
                return
            assert (width, height) == (1920, 1080), (width, height)
            px, py = 40, 60
            def move_to(x, y):
                nonlocal px, py
                dx, dy = x - px, y - py
                while dx or dy:
                    sx, sy = max(-400, min(400, dx)), max(-400, min(400, dy))
                    send(f"mouse_move {sx} {sy}")
                    dx, dy = dx - sx, dy - sy
                px, py = x, y

            def click(x, y):
                move_to(x, y)
                send("mouse_button 1")
                send("mouse_button 0")

            top = height - 506
            def menu_pixels():
                move_to(500, 100)
                frame = screenshot()[2]
                return b"".join(frame[(y*width)*3:(y*width+440)*3]
                                for y in range(top, height-44))

            if os.environ.get("WINDOW_TEST"):
                def drag(x, y, end_x, end_y):
                    move_to(x, y)
                    send("mouse_button 1")
                    move_to(end_x, end_y)
                    send("mouse_button 0")

                def rgb(frame, x, y):
                    start = (y * width + x)*3
                    return tuple(frame[start:start+3])

                drag(1141, 611, 1341, 731)  # System bottom-right corner.
                enlarged = screenshot()[2]
                assert rgb(enlarged, 1300, 700) == (0x25, 0x2f, 0x32), "System did not grow"
                bg = rgb(initial, 1346, 450)
                shadow = rgb(enlarged, 1346, 450)
                assert all(0 <= a-b < 35 for a, b in zip(bg, shadow)) and bg != shadow, (bg, shadow)
                click(900, 400)
                assert rgb(screenshot()[2], 1346, 450) == shadow, "Shadow accumulated on repaint"
                drag(1341, 500, 1000, 500)  # Shrink to the minimum width.
                assert rgb(screenshot()[2], 1200, 500) == rgb(initial, 1200, 500), "Shrinking left stale pixels"
                drag(586, 500, 386, 500)  # Left border.
                drag(900, 296, 900, 196)  # Top border.
                drag(386, 196, 900, 600)  # Top-left corner clamps to minimum size.
                assert rgb(screenshot()[2], 1070, 440) == (0x1d, 0x25, 0x28), "Top-left resizing failed"
                click(166, height-22)  # Hide System.
                type_keys(["3", *"resize", "spc", *"draft"])
                drag(1289, 721, 1489, 841)  # Notes grows and its Save button moves.
                click(1390, 470)
                click(230, height-22)  # Files.
                drag(1237, 671, 1437, 791)
                click(720, 450)  # New file; toolbar remains interactive.
                type_keys([*"sized", "dot", *"txt", "ret"])
                click(358, height-22)  # Terminal.
                drag(1455, 771, 1200, 620)
                type_keys([*"cat", "spc", "slash", *"disk", "slash", *"note", "ret"])
                wait_for(b"resize draft")
                type_keys([*"echo", "spc", *"draftpreserved"])
                drag(464, 248, 300, 100)
                type_keys(["ret"])
                wait_for(b"draftpreserved")
                type_keys([*"ls", "spc", "slash", *"disk", "ret"])
                wait_for(b"sized.txt")
                click(422, height-22)  # Browser.
                drag(1437, 879, 1687, 979)
                click(900, 205)
                type_keys([*"querydraft"])
                drag(1687, 979, 1350, 750)
                assert b"desktop failure" not in log.read_bytes()
                assert b"KERNEL PANIC" not in log.read_bytes()
                if os.environ.get("WINDOW_SCREEN"):
                    screenshot()
                    shutil.copy(screen, os.environ["WINDOW_SCREEN"])
                print("All app borders/corners, minimum sizes, content preservation, reflow and subtle shadows passed")
                return

            if os.environ.get("DISPLAY_TEST"):
                assert b"[OK] driver gop-graphics: active" in log.read_bytes()
                lw, lh = width, height
                def logical_click(x, y):
                    click((x * width + lw - 1)//lw, (y * height + lh - 1)//lh)

                def open_settings():
                    move_to(1810, 100)
                    send("mouse_button 2")
                    send("mouse_button 0")
                    rx = min(1810 * lw // width, lw - 244)
                    ry = min(100 * lh // height, lh - 208)
                    logical_click(rx + 60, ry + 90)
                    return min(rx, lw - 340), min(ry, lh - 473)

                def setting(offset, expected, button_x=None):
                    nonlocal lw, lh
                    cx, cy = open_settings()
                    start = len(log.read_bytes())
                    logical_click(cx + (button_x if button_x is not None else 60), cy + offset)
                    wait_for(expected, start)
                    canvas = expected.split(b"canvas ")[1]
                    lw, lh = map(int, canvas.split(b"x"))
                    type_keys(["esc", "esc"])  # Back to context menu, then dismiss.

                before = screenshot()[2]
                move_to(1810, 100)
                send("mouse_button 2")
                send("mouse_button 0")
                assert screenshot()[2] != before
                logical_click(1676 + 60, 100 + 22)  # Refresh.
                if os.environ.get("DISPLAY_SCREEN"):
                    open_settings()
                    screenshot()
                    shutil.copy(screen, os.environ["DISPLAY_SCREEN"])
                    type_keys(["esc", "esc"])
                    if os.environ.get("SCREEN_ONLY"):
                        print("Native-resolution display settings captured")
                        return
                setting(132, b"desktop 1600x900, zoom 100%, canvas 1600x900")
                assert screenshot()[2] != before
                setting(380, b"desktop 1920x1080, zoom 100%, canvas 1920x1080", 150)  # Undo.
                setting(132, b"desktop 1600x900, zoom 100%, canvas 1600x900")
                setting(282, b"desktop 1600x900, zoom 125%, canvas 1280x720")
                scaled = screenshot()[2]
                def sky(frame):
                    return b"".join(frame[(y*width+1100)*3:(y*width+1200)*3] for y in range(50,100))
                assert sky(scaled) == sky(before), "UI zoom resampled the wallpaper"
                if os.environ.get("TEXT_SCREEN"):
                    shutil.copy(screen, os.environ["TEXT_SCREEN"])

                setting(162, b"desktop 1280x720, zoom 125%, canvas 1024x576")
                setting(312, b"desktop 1280x720, zoom 150%, canvas 853x480")
                click(60, height - 22)
                type_keys([*"console", "ret", *"echo", "spc", *"scaledok", "ret"])
                wait_for(b"scaledok")
                type_keys([*"drivers", "ret"])
                wait_for(b"Graphics (GOP Framebuffer)")
                type_keys([*"gfxinfo", "ret"])
                wait_for(b"Native display: 1920x1080")
                wait_for(b"Desktop canvas: 853x480")
                wait_for(b"Hardware acceleration: false")
                setting(380, b"desktop 1920x1080, zoom 100%, canvas 1920x1080", 270)  # Reset.
                setting(132, b"desktop 1600x900, zoom 100%, canvas 1600x900")
                setting(102, b"desktop 1920x1080, zoom 100%, canvas 1920x1080")  # Explicit 1920x1080.
                cx, cy = open_settings()
                logical_click(cx + 40, cy + 380)  # Back button leaves the root menu open.
                type_keys(["esc"])
                assert b"desktop failure" not in log.read_bytes()
                print("Context menu, Refresh, Back, Undo, Reset, 1920x1080, zoom and scaled launch passed")
                return

            click(60, height - 22)
            opened = menu_pixels()
            click(160, top + 70)  # Clicking search must keep the menu open.
            type_keys([*"zzzz"])
            empty = menu_pixels()
            assert empty != opened
            type_keys(["ret"])
            assert menu_pixels() == empty, "Enter on empty results dismissed the menu"
            type_keys(["backspace"] * 4)
            click(300, top + 94 + 3*35 + 12)  # Internet category.
            internet = menu_pixels()
            assert internet != opened
            type_keys([*"console"])
            # Search is global even in Internet; alias must find Terminal.
            type_keys(["home", "delete", "c", "end", "ret"])
            type_keys([*"echo", "spc", *"launcherok", "ret"])
            wait_for(b"launcherok")

            click(60, height - 22)
            type_keys(["down"])
            selected = menu_pixels()
            assert selected != opened, "Down did not change selection"
            type_keys(["up"])
            assert menu_pixels() == opened, "Up did not restore first selection"
            type_keys(["tab", "down", "tab"])
            assert menu_pixels() != opened
            type_keys(["esc"])
            click(60, height - 22)
            click(70, top + 430)  # Restart confirmation.
            confirmation = menu_pixels()
            assert confirmation != opened
            click(70, top + 430)  # Cancel keeps the menu available.
            assert menu_pixels() == opened, "Cancel did not return to apps"
            click(500, 100)  # Outside dismisses.
            assert menu_pixels() != opened
            click(60, height - 22)
            click(60, height - 22)  # Launcher toggles closed.
            assert menu_pixels() != opened
            click(358, height - 22)  # Hide Terminal, revealing System.
            click(166, height - 22)  # Hide System, leaving the desktop.
            bare = menu_pixels()
            click(60, height - 22)
            type_keys(["esc"])
            assert menu_pixels() == bare, "Dismissing Start created a window on an empty desktop"
            assert b"desktop failure" not in log.read_bytes()
            print("Launcher search, editing, aliases, categories, navigation, launch and dismissal passed")
        finally:
            if vm.poll() is None:
                vm.terminate()


def main():
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        boot_dir = root / "boot/EFI/BOOT"
        boot_dir.mkdir(parents=True)
        shutil.copy("bootloader/target/x86_64-unknown-uefi/debug/my_bootloader.efi",
                    boot_dir / "BOOTX64.EFI")
        copy_wallpapers(root / "boot")
        shutil.copy("kernel/target/x86_64-open_kernel/debug/open_kernel", root / "boot/kernel.elf")
        (root / "data.img").write_bytes(b"OPENKERNEL-DISK1".ljust(1024 * 1024, b"\0"))
        boot(root, False)

    print("Themed desktop smoke test passed")


if __name__ == "__main__":
    main()
