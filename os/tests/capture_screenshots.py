"""Capture README images from the current QEMU build, using disposable demo data.

Run from the repository root: python3 tests/capture_screenshots.py
Browser results are supplied by an offline fixture; no external requests occur.
"""
import os
from pathlib import Path
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time
import zlib

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
from boot_assets import copy_wallpapers
import web_bridge


def write_png(ppm, destination):
    magic, dimensions, depth, pixels = ppm.split(b"\n", 3)
    width, height = map(int, dimensions.split())
    assert magic == b"P6" and depth == b"255" and len(pixels) == width * height * 3
    scanlines = bytearray()
    stride = width * 3
    for y in range(height):
        row = pixels[y * stride:(y + 1) * stride]
        scanlines.append(1)  # PNG Sub filtering is lossless.
        scanlines.extend((value - (row[i-3] if i >= 3 else 0)) & 255 for i, value in enumerate(row))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(scanlines, 7))
    png += chunk(b"IEND", b"")
    destination.write_bytes(png)
    print(f"Captured {destination.name}: {width}x{height}", flush=True)


def seed_disk(path):
    entries = [
        ("welcome.txt", b"Welcome to Open Os.\nA gaming-focused operating system in development.\n\nTry the Applications menu, resize a window, or explore the terminal.\nYour files in /disk survive a restart.\n"),
        ("roadmap.txt", b"Native gaming is the long-term goal.\n\nPlanned work includes accelerated graphics, audio, controller input, native game runtimes and broader hardware support.\n"),
        ("note", b"Build a focused system.\nKeep the desktop responsive.\nMeasure performance before making claims.\n"),
        ("docs", None),
    ]
    disk = bytearray(b"OPENKERNEL-DISK1".ljust(1024 * 1024, b"\0"))
    for index, (name, body) in enumerate(entries, 1):
        offset = index * 512
        encoded = name.encode()
        disk[offset] = len(encoded)
        disk[offset+1:offset+1+len(encoded)] = encoded
        struct.pack_into("<H", disk, offset+34, 0xffff if body is None else len(body))
        if body is not None:
            disk[offset+36:offset+36+len(body)] = body
    path.write_bytes(disk)


def main():
    os.chdir(ROOT)
    subprocess.run(["cargo", "build", "--target", "x86_64-unknown-uefi"], cwd="bootloader", check=True)
    served = threading.Event()

    def fixture(url, binary):
        if binary or not url.startswith("https://lite.duckduckgo.com/lite/?q="):
            raise ValueError("The screenshot fixture only supplies demonstration search results")
        entries = [
            ("graphics", "Display and HiDPI rendering - demo", "Native-resolution text, software framebuffer graphics and 200% UI scaling."),
            ("windows", "Desktop window management - demo", "Resizable windows, a searchable application menu and subtle translucent shadows."),
            ("drivers", "Driver discovery - demo", "Inspect registered drivers and PCI devices with drivers, devices and gfxinfo."),
            ("storage", "Files and persistent storage - demo", "Browse sample documents and save notes on the temporary screenshot disk."),
            ("gaming", "Native gaming roadmap - demo", "GPU acceleration, audio, controllers and native game runtimes are development goals."),
        ]
        html = "<html><body><table>" + "".join(
            f'<tr><td><a href="https://demo.open-os.invalid/{slug}">{title}</a></td>'
            f'<td class="result-snippet">{detail}</td></tr>' for slug, title, detail in entries
        ) + "</table></body></html>"
        served.set()
        return url, "text/html", html

    web_bridge.fetch = fixture

    def serve_fixture(sock):
        browser = web_bridge.DesktopBrowser()
        with sock, sock.makefile("rb") as stream:
            while line := stream.readline(256):
                command = line.decode("ascii").strip()
                try:
                    if not command.startswith("gui "):
                        raise ValueError("Only graphical browser requests are expected")
                    data = browser.request(command[4:])
                    status = 0
                except Exception as error:
                    data = str(error).encode("ascii", "replace")
                    status = 1
                # Let the emulated UART finish transmitting the request before
                # replying, then pace data for its small receive FIFO.
                time.sleep(.08)
                packet = struct.pack("<BH", status, len(data)) + data
                for offset in range(0, len(packet), 8):
                    sock.sendall(packet[offset:offset+8])
                    time.sleep(.004)

    with tempfile.TemporaryDirectory(prefix="open-os-screenshots-") as folder:
        temporary = Path(folder)
        volume = temporary / "boot"
        efi = volume / "EFI/BOOT"
        efi.mkdir(parents=True)
        copy_wallpapers(volume)
        shutil.copy("kernel/target/x86_64-open_kernel/debug/open_kernel", volume / "kernel.elf")
        shutil.copy("bootloader/target/x86_64-unknown-uefi/debug/my_bootloader.efi", efi / "BOOTX64.EFI")
        disk = temporary / "data.img"
        seed_disk(disk)
        serial = temporary / "serial.log"
        firmware = os.environ.get("OVMF_PATH", "/opt/homebrew/share/qemu/edk2-x86_64-code.fd")
        host, guest = socket.socketpair()
        worker = threading.Thread(target=serve_fixture, args=(host,), daemon=True)
        worker.start()
        args = [
            "qemu-system-x86_64", "-display", "none", "-monitor", "stdio",
            "-drive", f"if=pflash,format=raw,readonly=on,file={firmware}",
            "-drive", f"format=raw,file=fat:rw:{volume}",
            "-drive", f"if=ide,index=1,format=raw,file={disk}",
            "-serial", f"file:{serial}", "-chardev", f"socket,id=web,fd={guest.fileno()}",
            "-serial", "chardev:web", "-machine", "pc", "-m", "512M",
            "-vga", "std", "-global", "VGA.vgamem_mb=64", "-no-reboot",
        ]
        with guest, subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL,
                                     pass_fds=(guest.fileno(),)) as vm:
            def wait_for(marker, start=0):
                deadline = time.monotonic() + 45
                while time.monotonic() < deadline and vm.poll() is None:
                    if serial.exists() and marker in serial.read_bytes()[start:]:
                        return
                    time.sleep(.1)
                raise RuntimeError(serial.read_bytes()[-3000:] if serial.exists() else "No serial log")

            def send(command):
                vm.stdin.write((command + "\n").encode())
                vm.stdin.flush()
                time.sleep(.14)

            def keys(text):
                punctuation = {" ": "spc", "/": "slash", ".": "dot", "-": "minus", "_": "shift-minus", "\n": "ret"}
                for character in text:
                    key = punctuation.get(character, "shift-" + character.lower() if character.isupper() else character)
                    send("sendkey " + key)

            def key(name):
                send("sendkey " + name)

            pointer = [40, 60]

            def move(x, y):
                dx, dy = x-pointer[0], y-pointer[1]
                while dx or dy:
                    sx, sy = max(-400, min(400, dx)), max(-400, min(400, dy))
                    send(f"mouse_move {sx} {sy}")
                    dx, dy = dx-sx, dy-sy
                pointer[:] = [x, y]

            def click(x, y, button=1):
                move(x, y)
                send(f"mouse_button {button}")
                send("mouse_button 0")

            def drag(x, y, ex, ey):
                move(x, y)
                send("mouse_button 1")
                move(ex, ey)
                send("mouse_button 0")

            def snapshot():
                path = temporary / "frame.ppm"
                path.unlink(missing_ok=True)
                send(f"screendump {path}")
                deadline = time.monotonic() + 10
                while time.monotonic() < deadline:
                    if path.exists():
                        raw = path.read_bytes()
                        parts = raw.split(b"\n", 3)
                        if len(parts) == 4:
                            width, height = map(int, parts[1].split())
                            if len(parts[3]) == width*height*3:
                                return raw
                    time.sleep(.05)
                raise RuntimeError("Incomplete QEMU frame")

            def capture(name):
                move(1830, 985)
                time.sleep(1)
                previous, repeats = None, 0
                deadline = time.monotonic()+15
                while time.monotonic() < deadline:
                    frame = snapshot()
                    repeats = repeats+1 if frame == previous else 0
                    if repeats >= 2:
                        write_png(frame, ROOT / name)
                        return frame
                    previous = frame
                    time.sleep(.35)
                raise RuntimeError(f"Frame did not settle for {name}")

            def command(text, marker):
                start = len(serial.read_bytes())
                keys(text+"\n")
                wait_for(marker, start)
                time.sleep(.4)

            try:
                wait_for(b"desktop ready (ring 3)")
                drag(864, 312, 1460, 128)  # System to (1180, 110).
                click(230, 1058)  # Files.
                drag(1237, 671, 1557, 791)  # 880 x 440.
                drag(960, 372, 960, 518)  # Files to (680, 500).
                click(750, 635)  # Preview welcome.txt.
                click(60, 1058)
                capture("desktop.png")
                key("esc")
                click(1800, 450, 2)
                click(1740, 540)
                capture("display.png")
                key("esc")
                key("esc")
                click(1782, 1058)  # Original dark wallpaper.
                click(358, 1058)  # Terminal.
                drag(1455, 771, 1459, 893)  # 1000 x 650.
                drag(960, 262, 758, 216)  # Terminal to (260, 200).
                command("sysinfo", b"Kernel: open_kernel")
                command("drivers", b"Registered Drivers")
                command("gfxinfo", b"Hardware acceleration: false")
                command("ls /disk", b"roadmap.txt")
                capture("terminal.png")
                click(358, 1058)  # Hide Terminal.
                click(1782, 1058)  # Original light wallpaper.
                click(422, 1058)  # Browser.
                drag(1437, 879, 1617, 879)  # 1140 x 740.
                drag(960, 160, 870, 158)  # Browser to (390, 140).
                click(730, 210)
                keys("open os development\n")
                if not served.wait(timeout=10):
                    raise RuntimeError("Browser fixture was not requested")
                frame = capture("browser.png").split(b"\n", 3)[3]
                result_pixels = b"".join(frame[(y*1920+420)*3:(y*1920+1500)*3] for y in range(252, 350))
                assert any(result_pixels[i+1]-result_pixels[i] > 40 and result_pixels[i+1]-result_pixels[i+2] > 5
                           for i in range(0, len(result_pixels), 3)), "Browser results were not rendered"
                key("esc")
                time.sleep(.5)
                command("clear", b"root:/> ")
                command("sysinfo", b"Kernel: open_kernel")
                command("drivers", b"Registered Drivers")
                command("devices", b"Detected PCI functions")
                command("ls /bin", b"hello")
                capture("qemu_window.png")
                assert b"KERNEL PANIC" not in serial.read_bytes()
                assert b"desktop failure" not in serial.read_bytes()
            finally:
                if vm.poll() is None:
                    vm.terminate()
                    vm.wait(timeout=10)
    print("README screenshots refreshed from the current build; browser content uses the offline fixture.")


if __name__ == "__main__":
    main()
