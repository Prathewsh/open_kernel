#!/bin/bash
set -eo pipefail

# Define directories and outputs
BOOTLOADER_DIR="kernel/bootloader"
BUILD_DIR="build"
MNT_DIR="${BUILD_DIR}/mnt"

# Create build directory
mkdir -p "${BUILD_DIR}"

echo "🔨 Building the kernel..."
(cd kernel && cargo build)

echo "🔨 Building the UEFI bootloader..."
(cd "${BOOTLOADER_DIR}" && cargo build --target x86_64-unknown-uefi)

echo "📁 Copying files to the disk directory..."
# Use QEMU's virtual FAT driver instead of building a raw image with mtools
# This ensures OVMF can read the files without needing a partition table.
rm -rf "${MNT_DIR}"
mkdir -p "${MNT_DIR}/EFI/BOOT"

# Copy the bootloader to the standard UEFI boot path
cp "${BOOTLOADER_DIR}/target/x86_64-unknown-uefi/debug/my_bootloader.efi" "${MNT_DIR}/EFI/BOOT/BOOTX64.EFI"

# Copy the kernel to the root of the virtual partition
python3 kernel/boot_assets.py "${MNT_DIR}"

echo "🚀 Starting Open Os in QEMU..."
echo "UEFI menu: 1 Desktop (default) | 2 Terminal | 3 Hardware display resolution"
echo "Click Applications for apps and power options. Right-click the desktop for Refresh and Display settings. Press 4 for Terminal. Esc opens the full-screen shell."
echo "    Press Ctrl-C to stop QEMU."
# Note: You need the OVMF UEFI firmware. 
# macOS: brew install qemu (includes OVMF) -> /opt/homebrew/share/qemu/edk2-x86_64-code.fd
# Linux: apt install ovmf -> /usr/share/OVMF/OVMF_CODE.fd

OVMF_PATH=""
if [ -f "/opt/homebrew/share/qemu/edk2-x86_64-code.fd" ]; then
    OVMF_PATH="/opt/homebrew/share/qemu/edk2-x86_64-code.fd"
elif [ -f "/usr/share/OVMF/OVMF_CODE.fd" ]; then
    OVMF_PATH="/usr/share/OVMF/OVMF_CODE.fd"
else
    echo "⚠️ Warning: OVMF firmware not found. Please install OVMF or update the OVMF_PATH in this script."
    exit 1
fi

# Keep the data volume outside the disposable FAT boot tree.
DATA_IMG="${BUILD_DIR}/data.img"
if [ ! -e "$DATA_IMG" ]; then
    (set -C; printf 'OPENKERNEL-DISK1' > "$DATA_IMG")
    dd if=/dev/zero of="$DATA_IMG" bs=512 seek=2047 count=1 conv=notrunc 2>/dev/null
fi

python3 os/web_bridge.py qemu-system-x86_64 \
    -drive if=pflash,format=raw,readonly=on,file="${OVMF_PATH}" \
    -drive format=raw,file=fat:rw:"${MNT_DIR}" \
    -drive if=ide,index=1,format=raw,file="${DATA_IMG}" \
    -serial stdio \
    -machine pc \
    -m 512M -vga std -global VGA.vgamem_mb=64 \
    -k en-us 2>&1 | tee serial.log
