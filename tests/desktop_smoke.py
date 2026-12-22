"""Boot with the real UEFI menu, exercise the PS/2 dock and check saved data."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time


def boot(root, terminal):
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

            width, height, _ = screenshot()
            # Pointer starts at (40,60). Move to the center of Notes.
            send(f"mouse_move {width // 2 + 36 - 40} {height - 60 - 60}")
            send("mouse_button 1")
            send("mouse_button 0")
            type_keys(["h", "i"])
            # Launch an ELF from the window while Notes has an unsaved draft.
            send("mouse_move 72 0")
            send("mouse_button 1")
            send("mouse_button 0")
            # Check the rendered pixels as well as the shell's serial mirror.
            x, y = (width - 560) // 2, (height - 320) // 2 - 26

            def capture():
                time.sleep(.35)
                _, _, pixels = screenshot()
                rows = []
                outside = bytearray()
                for row in range(height):
                    line = pixels[row * width * 3:(row + 1) * width * 3]
                    if y + 51 <= row < y + 51 + 12 * 17:
                        rows.append(line[(x + 24) * 3:(x + 536) * 3])
                    # The real-time clock in the top bar changes independently.
                    if row < 34:
                        continue
                    if y <= row < y + 320:
                        line = line[:x * 3] + line[(x + 560) * 3:]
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
            latest = output()
            type_keys(["pgup"])
            older = output()
            assert older != latest, "Page Up did not scroll"
            # One row overlaps between successive pages of 12 rows.
            line_size = 512 * 17 * 3
            assert older[-line_size:] == latest[:line_size]
            type_keys(["pgdn"])
            assert output() == latest, "Page Down did not restore the latest output"
            # Repeat help until the 96-line ring wraps. At the upper limit
            # the final jump is seven lines, leaving five overlapping rows.
            type_keys(["up", "ret", "up", "ret"])
            time.sleep(1)
            for _ in range(7):
                send("sendkey pgup")
                time.sleep(.25)
            near_top = output()
            type_keys(["pgup"])
            top = output()
            assert top != near_top
            assert top[-5 * line_size:] == near_top[:5 * line_size]
            type_keys(["pgup"])
            assert output() == top, "scrolling past the oldest row"
            type_keys([*"clear", "ret"])
            empty = output()
            assert empty == bytes.fromhex("18192c") * (512 * 17 * 12)
            type_keys(["pgup"])
            assert output() == empty, "clear left stale scrollback"
            type_keys(["tab", "3", "ret", "esc"])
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
        shutil.copy("target/x86_64-open_kernel/debug/open_kernel", root / "boot/kernel.elf")
        (root / "data.img").write_bytes(b"OPENKERNEL-DISK1".ljust(1024 * 1024, b"\0"))
        boot(root, False)
        boot(root, True)
    print("Desktop, terminal commands, mouse, note and boot tests passed")


if __name__ == "__main__":
    main()
