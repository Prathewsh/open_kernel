"""Run with python3 tests/scheduler_smoke.py after building both debug binaries."""

import os
from pathlib import Path
import re
import select
import shutil
import subprocess
import tempfile
import time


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


def check(vm):
    def command(line):
        vm.stdin.write((line + "\r").encode())
        vm.stdin.flush()
        return read_prompt(vm)

    def runs():
        output = command("ps")
        match = re.search(r"2\s+Sleeping\s+(\d+)\s+demo", output)
        assert match, output
        return int(match[1])

    read_prompt(vm)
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
    vm.stdin.write(b"shutdown\r")
    vm.stdin.flush()
    status = vm.wait(timeout=8)
    output = vm.stdout.read()
    assert status == 0 and b"shutting down system..." in output, (status, output)


def main():
    firmware = os.environ.get("OVMF_PATH", "/opt/homebrew/share/qemu/edk2-x86_64-code.fd")
    with tempfile.TemporaryDirectory() as folder:
        disk = Path(folder)
        boot = disk / "EFI/BOOT"
        boot.mkdir(parents=True)
        shutil.copy("bootloader/target/x86_64-unknown-uefi/debug/my_bootloader.efi",
                    boot / "BOOTX64.EFI")
        shutil.copy("target/x86_64-open_kernel/debug/open_kernel", disk / "kernel.elf")
        args = [
            "qemu-system-x86_64", "-display", "none", "-monitor", "none",
            "-drive", f"if=pflash,format=raw,readonly=on,file={firmware}",
            "-drive", f"format=raw,file=fat:rw:{disk}",
            "-serial", "stdio", "-machine", "pc",
        ]
        for reboot in (False, True):
            with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as vm:
                try:
                    if reboot:
                        check(vm)
                    else:
                        read_prompt(vm)
                    check_power(vm, reboot)
                finally:
                    if vm.poll() is None:
                        vm.terminate()
    print("Scheduler and power smoke tests passed")


if __name__ == "__main__":
    main()
