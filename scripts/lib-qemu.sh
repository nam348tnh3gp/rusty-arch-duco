#!/usr/bin/env bash
# shellcheck disable=SC2034
# source scripts/lib-qemu.sh ; qemu_base <x86_64|aarch64> <image>   -> mảng QEMU_CMD
# (image mở ở chế độ snapshot: không ghi vào file thật)
qemu_base() {
  local arch=$1 img=$2
  case "$arch" in
    x86_64)
      QEMU_CMD=(qemu-system-x86_64 -m 2048 -smp 2 -machine accel=tcg -cpu max
        -drive "file=$img,format=raw,snapshot=on")
      ;;
    aarch64)
      QEMU_CMD=(qemu-system-aarch64 -machine virt -cpu max -smp 2 -m 2048
        -bios /usr/share/qemu-efi-aarch64/QEMU_EFI.fd
        -drive "file=$img,format=raw,if=none,id=hd0,snapshot=on" -device "virtio-blk-pci,drive=hd0"
        # romfile= (rỗng): không cần efi-virtio.rom (gói ipxe-qemu) — apt --no-install-recommends không cài nó
        -netdev user,id=n0 -device "virtio-net-pci,netdev=n0,romfile=")
      ;;
    *) echo "arch không hỗ trợ: $arch" >&2; return 1 ;;
  esac
}
