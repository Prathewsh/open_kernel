"""Stage the kernel and full-resolution wallpapers on a UEFI boot volume."""
import json
from pathlib import Path
import shutil
import subprocess
import sys


def copy_wallpapers(destination):
    result = subprocess.run(["cargo", "build", "--message-format=json"],
                            cwd="kernel", check=True, stdout=subprocess.PIPE, text=True)
    asset_dir = None
    for line in result.stdout.splitlines():
        message = json.loads(line)
        if message.get("reason") == "build-script-executed":
            candidate = Path(message["out_dir"])
            if (candidate / "light.wall").is_file() and (candidate / "dark.wall").is_file():
                asset_dir = candidate
    if asset_dir is None:
        raise RuntimeError("Kernel build did not produce the wallpaper assets")
    destination = Path(destination)
    destination.mkdir(parents=True, exist_ok=True)
    for name in ("light.wall", "dark.wall"):
        shutil.copy(asset_dir / name, destination / name)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("Usage: python3 boot_assets.py BOOT_VOLUME_DIRECTORY")
    destination = Path(sys.argv[1])
    copy_wallpapers(destination)
    shutil.copy("kernel/target/x86_64-open_kernel/debug/open_kernel", destination / "kernel.elf")
