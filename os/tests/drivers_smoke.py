"""Exercise the driver registry and PCI discovery with real QEMU hardware."""
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

from scheduler_smoke import read_prompt, send


import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from boot_assets import copy_wallpapers


def main():
    firmware = os.environ.get("OVMF_PATH", "/opt/homebrew/share/qemu/edk2-x86_64-code.fd")
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        boot = root / "boot/EFI/BOOT"
        boot.mkdir(parents=True)
        shutil.copy("bootloader/target/x86_64-unknown-uefi/debug/my_bootloader.efi", boot / "BOOTX64.EFI")
        copy_wallpapers(root / "boot")
        shutil.copy("kernel/target/x86_64-open_kernel/debug/open_kernel", root / "boot/kernel.elf")
        disk = root / "data.img"
        disk.write_bytes(b"OPENKERNEL-DISK1".ljust(1024 * 1024, b"\0"))
        base = [
            "qemu-system-x86_64", "-display", "none", "-monitor", "none",
            "-drive", f"if=pflash,format=raw,readonly=on,file={firmware}",
            "-drive", f"format=raw,file=fat:rw:{root / 'boot'}",
            "-drive", f"if=ide,index=1,format=raw,file={disk}",
            "-serial", "stdio", "-machine", "pc", "-vga", "std", "-no-reboot",
        ]
        for bridge in (False, True):
            extra = ["-device", "pci-bridge,id=testbridge,chassis_nr=1",
                     "-device", "virtio-rng-pci,bus=testbridge,addr=0x3"] if bridge else []
            with subprocess.Popen(base + extra, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as vm:
                try:
                    initial = read_prompt(vm)
                    assert "[OK] driver gop-graphics: active" in initial, initial
                    registry = send(vm, "drivers")
                    assert "gop-graphics" in registry and "active" in registry, registry
                    info = send(vm, "gfxinfo")
                    assert "Native display: 1920x1080" in info, info
                    assert "Format: 32-bit" in info, info
                    assert "Hardware acceleration: false" in info, info
                    assert "Hardware mode switching: false" in info, info
                    devices = send(vm, "devices")
                    assert re.search(r"00:02\.0 1234:1111 03:00:00 Display\s+driver: gop-graphics", devices), devices
                    assert "00:01.1" in devices and "00:01.3" in devices, devices
                    if bridge:
                        assert re.search(r"01:03\.0 1af4:.*driver: none", devices), devices
                    assert send(vm, "lspci").split("Detected PCI functions:")[1] == devices.split("Detected PCI functions:")[1]
                    vm.stdin.write(b"shutdown\r")
                    vm.stdin.flush()
                    assert vm.wait(timeout=8) == 0
                finally:
                    if vm.poll() is None:
                        vm.terminate()
    print("Driver initialization, display capabilities, PCI matching, multifunction and bridged discovery passed")


if __name__ == "__main__":
    main()
