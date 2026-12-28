"""Run with python3 tests/scheduler_smoke.py after building both debug binaries."""

import os
from pathlib import Path
import re
import select
import shutil
import subprocess
import tempfile
import time


import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from boot_assets import copy_wallpapers


def read_prompt(vm):
    data = bytearray()
    deadline = time.monotonic() + 30
    while not data.endswith(b"root:/> "):
        timeout = max(0, deadline - time.monotonic())
        if not select.select([vm.stdout], [], [], timeout)[0]:
            raise TimeoutError(data[-500:])
        chunk = os.read(vm.stdout.fileno(), 4096)
        if not chunk:
            raise RuntimeError(data[-500:])
        data.extend(chunk)
    return data.decode(errors="replace")


def send(vm, line):
    vm.stdin.write((line + "\r").encode())
    vm.stdin.flush()
    return read_prompt(vm)


def check(vm):
    def command(line):
        return send(vm, line)

    def runs():
        output = command("ps")
        match = re.search(r"2\s+Sleeping\s+(\d+)\s+demo", output)
        assert match, output
        return int(match[1])

    read_prompt(vm)
    assert "persisted value" in command("cat /disk/note")
    assert "persisted value" in command("run /bin/note")
    assert "wrote to file" in command("write /disk/note updated")
    assert "updated" in command("run /bin/note")
    assert "Hello from ring 3!" in command("run /bin/hello")
    assert re.search(r"\n[0-9]+\n", command("run /bin/ticks"))
    assert "user page fault" in command("run /bin/fault")
    assert "Hello from ring 3!" in command("run /bin/hello")
    assert "unsupported ELF" in command("run /disk/note")
    assert "removed" in command("rm /disk/note")
    assert "pid 2" in command("spawn demo")
    initial = runs()
    time.sleep(1.5)
    assert runs() > initial
    assert "protected" in command("kill 1")
    assert "Killed task pid 2" in command("kill 2")
    assert "pid 3" in command("spawn replacement")
    assert "demo" not in command("ps")
    assert "dropped input events: 0" in command("irqstat")


def check_power(vm, reboot):
    if reboot:
        vm.stdin.write(b"reboot\r")
        vm.stdin.flush()
        output = read_prompt(vm)
        assert "open_kernel booting..." in output, output
        assert "file not found" in send(vm, "cat /disk/note")
        assert "Try: write" in send(vm, "run /bin/note")
    vm.stdin.write(b"shutdown\r")
    vm.stdin.flush()
    status = vm.wait(timeout=8)
    output = vm.stdout.read()
    assert status == 0 and b"shutting down system..." in output, (status, output)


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
        for reboot in (False, True):
            with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as vm:
                try:
                    if reboot:
                        check(vm)
                    else:
                        assert "mounted /disk" in read_prompt(vm)
                        assert "wrote to file" in send(vm, "write /disk/note persisted value")
                    check_power(vm, reboot)
                finally:
                    if vm.poll() is None:
                        vm.terminate()
    print("Userspace, persistence, scheduler and power smoke tests passed")


if __name__ == "__main__":
    main()
