#!/usr/bin/env bash
# Chạy image aarch64 trong Termux (Android) bằng QEMU, boot trực tiếp kernel (không cần UEFI).
#
#   pkg install -y qemu-system-aarch64-headless xz-utils
#   bash run-termux.sh arch-duco-aarch64-cli.img.xz kernel initramfs.img
#
# Thoát QEMU: Ctrl+A rồi X.   Đăng nhập: root / duco  hoặc  miner / miner
set -euo pipefail
XZ=${1:?cách dùng: $0 <image.img.xz> <kernel> <initramfs.img> [RAM_MB]}
KERNEL=${2:?thiếu file kernel}
INITRD=${3:?thiếu file initramfs.img}
RAM=${4:-1024}
IMG=${XZ%.xz}

[ -f "$IMG" ] || xz -dk "$XZ"

exec qemu-system-aarch64 \
  -machine virt -cpu max -smp 2 -m "$RAM" -nographic \
  -kernel "$KERNEL" -initrd "$INITRD" \
  -append "root=/dev/vda3 rw console=ttyAMA0,115200 loglevel=4 random.trust_cpu=on" \
  -drive "file=$IMG,format=raw,if=virtio" \
  -netdev user,id=n0 -device virtio-net-pci,netdev=n0 \
  -device virtio-rng-pci
