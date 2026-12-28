"""Offline QEMU test with a deterministic HTTPS fixture."""
import os
from pathlib import Path
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import threading
from scheduler_smoke import read_prompt, send

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import web_bridge


import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from boot_assets import copy_wallpapers


def fixture(url, binary):
    if not binary:
        assert url == "https://lite.duckduckgo.com/lite/?q=test+exe"
        return url, "text/html", '<a href="https://example.org/test.exe">Test EXE</a>'
    assert url == "https://example.org/test.exe"
    image = bytearray(1024)
    image[:2] = b"MZ"
    struct.pack_into("<I", image, 60, 128)
    struct.pack_into("<IHH12xHH", image, 128, 0x4550, 0x8664, 1, 240, 0x22)
    struct.pack_into("<H14xI4xQII", image, 152, 0x20b, 4096, 0x140000000, 4096, 512)
    struct.pack_into("<II4xH", image, 208, 8192, 512, 3)
    struct.pack_into("<8sIIII12xI", image, 392, b".text", 9, 4096, 512, 512, 0x60000020)
    image[512:521] = bytes.fromhex("b8 28000000 83 c0 02 c3")
    return image


def main():
    firmware = os.environ.get("OVMF_PATH", "/opt/homebrew/share/qemu/edk2-x86_64-code.fd")
    with tempfile.TemporaryDirectory() as folder:
        volume = Path(folder) / "data.img"
        volume.write_bytes(b"OPENKERNEL-DISK1".ljust(1024 * 1024, b"\0"))
        disk = Path(folder) / "boot"
        boot = disk / "EFI/BOOT"
        boot.mkdir(parents=True)
        shutil.copy("bootloader/target/x86_64-unknown-uefi/debug/my_bootloader.efi",
                    boot / "BOOTX64.EFI")
        copy_wallpapers(disk)
        shutil.copy("kernel/target/x86_64-open_kernel/debug/open_kernel", disk / "kernel.elf")
        args = [
            "qemu-system-x86_64", "-display", "none", "-monitor", "none",
            "-drive", f"if=pflash,format=raw,readonly=on,file={firmware}",
            "-drive", f"format=raw,file=fat:rw:{disk}",
            "-drive", f"if=ide,index=1,format=raw,file={volume}",
            "-serial", "stdio", "-machine", "pc",
        ]
        web_bridge.fetch = fixture
        host, guest = socket.socketpair()
        threading.Thread(target=web_bridge.serve, args=(host,), daemon=True).start()
        args += ["-chardev", f"socket,id=web,fd={guest.fileno()}", "-serial", "chardev:web"]
        with guest, subprocess.Popen(args, pass_fds=(guest.fileno(),),
                                     stdin=subprocess.PIPE, stdout=subprocess.PIPE) as vm:
            try:
                read_prompt(vm)
                for cmd, expected in [("web test exe", "[1] Test EXE"),
                                      ("download 1", "Saved 1024"),
                                      ("run /home/download.exe", "exit status 42"),
                                      ("download 1", "Cannot save"),
                                      ("run /bin/hello", "Hello from ring 3!")]:
                    output = send(vm, cmd)
                    assert expected in output, output
            finally:
                vm.terminate()
        print("Browser and PE smoke test passed")


if __name__ == "__main__":
    main()
