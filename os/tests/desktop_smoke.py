"""Boot with the real UEFI menu, exercise the PS/2 taskbar and check saved data."""
import os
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
    if os.environ.get("BROWSER_TEST"):
        import sys
        args[:0] = [sys.executable, "web_bridge.py"]
    if workspace:
        args.remove("-no-reboot")
    with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL) as vm:
        def wait_for(marker):
            deadline = time.monotonic() + 35
            while time.monotonic() < deadline and vm.poll() is None:
                if marker in log.read_bytes():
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
            if terminal:
                send("sendkey 2")
            wait_for(b"root:/> ")
            marker = b"desktop ready (ring 3)"
            if terminal:
                assert marker not in log.read_bytes()
                type_keys([*"desktop", "ret"])
                wait_for(marker)
                return
            assert marker in log.read_bytes()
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
            assert (width, height) == (1920, 1080), (width, height)
            # Move from (40, 60) to the theme button and compare exposed wallpaper.
            def move(dx, dy):
                while dx or dy:
                    sx, sy = max(-400, min(400, dx)), max(-400, min(400, dy))
                    send(f"mouse_move {sx} {sy}")
                    dx, dy = dx - sx, dy - sy

            if workspace:
                px, py = 40, 60

                def click(x, y):
                    nonlocal px, py
                    move(x - px, y - py)
                    px, py = x, y
                    send("mouse_button 1")
                    send("mouse_button 0")

                if os.environ.get("BROWSER_TEST"):
                    click(68, height-50)
                    click(236, height-350)
                    type_keys([*"rust", "spc", *"language", "ret"])
                    wait_for(b"gui go rust language")
                    time.sleep(3)
                    results = screenshot()[2]
                    if os.environ.get("BROWSER_SCREEN"):
                        shutil.copy(screen, os.environ["BROWSER_SCREEN"])
                    click(690, 270)
                    wait_for(b"gui link 000")
                    time.sleep(3)
                    def content(frame):
                        return b''.join(frame[(y*width+490)*3:(y*width+1430)*3]
                                        for y in range(250, 850))
                    assert content(screenshot()[2]) != content(results)
                    click(520, 212)
                    wait_for(b"gui back")
                    time.sleep(.5)
                    assert content(screenshot()[2]) == content(results)
                    send("quit")
                    return

                def power(restart):
                    click(68, height - 50)
                    click(80 if restart else 260, height - 140)
                    if restart:
                        click(260, height - 140)
                    else:
                        # Poweroff closes the monitor before a release can be sent.
                        send("mouse_button 1")

                def file_click(x, y):
                    click((width - 560) // 2 + x, (height - 320) // 2 - 26 + y)

                click(68, height - 50)
                click(250, height - 290)  # Files from Start
                file_click(110, 100)
                type_keys([*"docs", "ret"])
                file_click(70, 135)
                type_keys(["ret"])
                file_click(42, 100)
                type_keys([*"test", "ret"])
                file_click(70, 135)
                type_keys(["ret", *"hello"])
                file_click(480, 280)
                file_click(70, 135)
                file_click(246, 100)
                type_keys([*"draft", "ret"])
                file_click(70, 135)
                file_click(310, 100)
                file_click(450, 100)
                type_keys(["2", "ret"])
                assert b"draft2" in (root / "data.img").read_bytes()
                file_click(70, 160)
                file_click(514, 100)
                type_keys(["ret"])
                data = (root / "data.img").read_bytes()
                assert b"docs" in data and b"draft" in data and b"hello" in data
                assert b"draft2" not in data
                power(True)
                wait_for(b"rebooting system...")
                deadline = time.monotonic() + 45
                while log.read_bytes().count(marker) < 2:
                    if time.monotonic() > deadline:
                        raise AssertionError(log.read_bytes()[-600:])
                    time.sleep(.2)
                px, py = 40, 60
                type_keys(["4", *"cat", "spc", "slash", *"disk", "slash", *"docs", "slash", *"draft", "ret"])
                wait_for(b"cat /disk/docs/draft\nhello")
                power(False)
                assert vm.wait(timeout=12) == 0
                assert b"shutting down system..." in log.read_bytes()
                return

            # Exercise the list, preview and multiline editor separately.
            fx, fy = (width - 560) // 2, (height - 320) // 2 - 26
            type_keys(["2"])
            move(fx + 100 - 40, fy + 135 - 60)

            def wheel_roundtrip(delta, region):
                def sample():
                    pixels = screenshot()[2]
                    left, top, right, bottom = region
                    return b"".join(
                        pixels[((fy+r)*width+fx+left)*3:((fy+r)*width+fx+right)*3]
                        for r in range(top, bottom)
                    )
                before = sample()
                # HMP takes positive Z for wheel up. Positive list offsets go down.
                send(f"mouse_move 0 0 {-delta}")
                assert sample() != before, f"Wheel ignored in {region}"
                send(f"mouse_move 0 0 {delta}")
                assert sample() == before, f"Wheel did not reverse in {region}"

            wheel_roundtrip(1, (40, 125, 95, 272))
            send("mouse_button 1")
            send("mouse_button 0")
            move(300, 0)
            wheel_roundtrip(1, (326, 136, 540, 244))
            type_keys(["ret"])
            wheel_roundtrip(-1, (24, 92, 340, 236))
            type_keys(["esc", "1"])
            move(width - 138 - (fx + 400), 17 - (fy + 135))
            time.sleep(1)
            strip = slice((height - 110) * width * 3, (height - 106) * width * 3)
            for dark in (True, False):
                send("mouse_button 1")
                send("mouse_button 0")
                deadline = time.monotonic() + 15
                while (screenshot()[2][strip] != initial[strip]) != dark:
                    if time.monotonic() > deadline:
                        raise AssertionError(f"Wallpaper did not switch (dark={dark})")
            # Move to the center of Notes.
            move(width // 2 + 36 - (width - 138), height - 60 - 17)
            send("mouse_button 1")
            send("mouse_button 0")
            type_keys(["h", "i"])
            # Launch an ELF from the window while Notes has an unsaved draft.
            send("mouse_move 72 0")
            send("mouse_button 1")
            send("mouse_button 0")
            # Check the rendered pixels as well as the shell's serial mirror.
            x, y = (width - 996) // 2, (height - 528) // 2 - 30

            # Grab the title bar, drag while held, then move away after release.
            grab_x, grab_y = x + 400, y + 16
            move(grab_x - (width // 2 + 108), grab_y - (height - 60))
            send("mouse_button 1")
            move(128, 72)

            def pixel(frame, px, py):
                start = (py * width + px) * 3
                return frame[start:start + 3]

            deadline = time.monotonic() + 10
            while True:
                dragged = screenshot()[2]
                if pixel(dragged, x + 578, y + 88) == bytes.fromhex("202020"):
                    break
                assert time.monotonic() < deadline, "Terminal did not follow the pointer"
            assert pixel(dragged, x + 30, y + 50) == pixel(initial, x + 30, y + 50)
            send("mouse_button 0")
            move(100, -100)
            x, y = x + 128, y + 72
            released = screenshot()[2]
            assert pixel(released, x + 400, y + 16) == bytes.fromhex("202020")

            def capture():
                time.sleep(.35)
                _, _, pixels = screenshot()
                rows = []
                outside = bytearray()
                for row in range(height):
                    line = pixels[row * width * 3:(row + 1) * width * 3]
                    if y + 40 <= row < y + 40 + 29 * 16:
                        rows.append(line[(x + 10) * 3:(x + 970) * 3])
                    # The real-time clock in the top bar changes independently.
                    if row < 34:
                        continue
                    if y <= row < y + 528:
                        line = line[:x * 3] + line[(x + 996) * 3:]
                    outside.extend(line)
                return b"".join(rows), outside

            initial, desktop = capture()

            def output():
                text, surrounding = capture()
                assert surrounding == desktop, "Terminal changed pixels outside its window"
                return text

            type_keys([*"ls", "spc", "slash", *"bin", "ret"])
            wait_for(b"Directory listing [/bin]")
            listing = output()
            assert listing != initial
            type_keys([*"run", "spc", "slash", *"bin", "slash", *"hello", "ret"])
            wait_for(b"run /bin/hello\nHello from ring 3!")
            assert output() != listing
            type_keys(["p", "d", "left", "w", "ret", "up", "ret"])
            wait_for(b"pwd\n/\npwd\n/\n")
            type_keys([*"sysinfo", "ret"])
            wait_for(b"OS:     Open Os")
            type_keys([*"help", "ret"])
            type_keys(["up", "ret"])
            latest = output()
            send("mouse_move 0 0 1")
            assert output() == latest, "Wheel outside Terminal changed scrollback"
            move(486, 240)  # Over the scrollbar, outside the captured text.
            _, desktop = capture()  # The cursor moved across the window boundary.
            line_size = 960 * 16 * 3
            send("mouse_move 0 0 1")
            scrolled = output()
            assert scrolled != latest, "Mouse wheel did not scroll Terminal"
            assert scrolled[3 * line_size:] == latest[:-3 * line_size]
            send("mouse_move 0 0 -1")
            assert output() == latest, "Wheel did not restore the latest rows"
            type_keys(["pgup"])
            older = output()
            assert older != latest, "Page Up did not scroll"
            # One row overlaps between successive pages of 29 rows.
            assert older[-line_size:] == latest[:line_size]
            type_keys(["pgdn"])
            assert output() == latest, "Page Down did not restore the latest output"
            # Repeat help until the 96-line ring wraps. At the upper limit
            # the final jump is 11 lines, leaving 18 overlapping rows.
            type_keys(["up", "ret", "up", "ret"])
            time.sleep(1)
            for _ in range(2):
                send("sendkey pgup")
                time.sleep(.25)
            near_top = output()
            type_keys(["pgup"])
            top = output()
            assert top != near_top
            assert top[-18 * line_size:] == near_top[:18 * line_size]
            type_keys(["pgup"])
            assert output() == top, "scrolling past the oldest row"
            type_keys([*"clear", "ret"])
            empty = output()
            assert empty[line_size:] == bytes.fromhex("222834") * (960 * 16 * 28)
            type_keys(["pgup"])
            assert output() == empty, "clear left stale scrollback"
            type_keys(["tab", "tab", "3", "ret", "esc"])
            time.sleep(.7)
            type_keys([*"cat", "spc", "slash", *"disk", "slash", *"note", "ret"])
            wait_for(b"cat /disk/note\nhi\n")
            assert b"desktop failure" not in log.read_bytes()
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
        if os.environ.get("BROWSER_TEST"):
            boot(root, False, workspace=True)
            print("Browser search, link and back passed")
            return
        if os.environ.get("WORKSPACE_TEST"):
            boot(root, False, workspace=True)
            print("Start, file management, restart, persistence and shutdown passed")
            return
        # Seed enough entries and lines to overflow each Files viewport.
        with (root / "data.img").open("r+b") as volume:
            for i in range(8):
                name = f"file{i}".encode()
                body = b"".join(f"Line {j:02} in document {i}\n".encode() for j in range(16))
                volume.seek(512 * (i + 1))
                volume.write(bytes([len(name)]) + name.ljust(33, b"\0"))
                volume.write(len(body).to_bytes(2, "little") + body)
        boot(root, False)
        boot(root, True)
    print("Desktop, terminal commands, mouse, note and boot tests passed")


if __name__ == "__main__":
    main()
