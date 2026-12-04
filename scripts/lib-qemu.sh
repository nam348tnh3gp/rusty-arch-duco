#!/usr/bin/env bash
# shellcheck disable=SC2034
# source scripts/lib-qemu.sh ; qemu_base <x86_64|aarch64> <image>   -> mảng QEMU_CMD
# (image mở ở chế độ snapshot: không ghi vào file thật)
qemu_base() {
  local arch=$1 img=$2
  case "$arch" in
    x86_64)
      # Host x86_64 có /dev/kvm → KVM; không thì TCG (tự động dự phòng)
      local xaccel=(-machine accel=tcg -cpu max)
      if [ "$(uname -m)" = x86_64 ] && [ -r /dev/kvm ] && [ -w /dev/kvm ]; then
        xaccel=(-machine accel=kvm -cpu host)
        echo "==> x86_64: dùng KVM" >&2
      else
        echo "==> x86_64: không có KVM, dùng TCG (chậm)" >&2
      fi
      QEMU_CMD=(qemu-system-x86_64 -m 2048 -smp 2 "${xaccel[@]}"
        -drive "file=$img,format=raw,snapshot=on")
      ;;
    aarch64)
      # Runner ARM + có /dev/kvm → chạy KVM (nhanh như máy thật); không thì TCG.
      # pauth-impdef=on: tăng tốc TCG rất nhiều so với cpu max mặc định (pointer auth kiểu QARMA).
      local accel=(-accel tcg,thread=multi -cpu max,pauth-impdef=on)
      if [ "$(uname -m)" = aarch64 ] && [ -r /dev/kvm ] && [ -w /dev/kvm ]; then
        accel=(-accel kvm -cpu host)
        echo "==> aarch64: dùng KVM" >&2
      else
        echo "==> aarch64: không có KVM, dùng TCG (chậm)" >&2
      fi
      QEMU_CMD=(qemu-system-aarch64 -machine virt,gic-version=max "${accel[@]}" -smp 2 -m 2048
        -bios /usr/share/qemu-efi-aarch64/QEMU_EFI.fd
        -drive "file=$img,format=raw,if=none,id=hd0,snapshot=on" -device "virtio-blk-pci,drive=hd0"
        # romfile= (rỗng): không cần efi-virtio.rom (gói ipxe-qemu)
        -netdev user,id=n0 -device "virtio-net-pci,netdev=n0,romfile=")
      ;;
    *) echo "arch không hỗ trợ: $arch" >&2; return 1 ;;
  esac
}
