#!/usr/bin/env bash
# shellcheck disable=SC2034
# source scripts/lib-qemu.sh
#   qemu_base   <x86_64|aarch64> <image>                 -> mảng QEMU_CMD (boot qua firmware UEFI/BIOS)
#   qemu_direct aarch64 <image> <kernel> <initramfs>     -> mảng QEMU_CMD (boot thẳng kernel, bỏ qua UEFI+GRUB; nhanh hơn nhiều khi chạy TCG)
# (image mở ở chế độ snapshot: không ghi vào file thật)

have_kvm() { [ -r /dev/kvm ] && [ -w /dev/kvm ]; }

# Chọn accelerator cho aarch64 -> mảng QEMU_ACCEL
_aarch64_accel() {
  # Runner ARM + có /dev/kvm → KVM (nhanh như máy thật); không thì TCG.
  # pauth-impdef=on: tăng tốc TCG rất nhiều so với `-cpu max` mặc định.
  if [ "$(uname -m)" = aarch64 ] && have_kvm; then
    QEMU_ACCEL=(-accel kvm -cpu host)
    echo "==> aarch64: dùng KVM" >&2
  else
    QEMU_ACCEL=(-accel tcg,thread=multi -cpu max,pauth-impdef=on)
    echo "==> aarch64: không có KVM, dùng TCG (chậm)" >&2
  fi
}

qemu_base() {
  local arch=$1 img=$2
  case "$arch" in
    x86_64)
      # Host x86_64 có /dev/kvm → KVM; không thì TCG (tự động dự phòng)
      local xaccel=(-machine accel=tcg -cpu max)
      if [ "$(uname -m)" = x86_64 ] && have_kvm; then
        xaccel=(-machine accel=kvm -cpu host)
        echo "==> x86_64: dùng KVM" >&2
      else
        echo "==> x86_64: không có KVM, dùng TCG (chậm)" >&2
      fi
      QEMU_CMD=(qemu-system-x86_64 -m 2048 -smp 2 "${xaccel[@]}"
        -drive "file=$img,format=raw,snapshot=on")
      ;;
    aarch64)
      _aarch64_accel
      QEMU_CMD=(qemu-system-aarch64 -machine virt,gic-version=max "${QEMU_ACCEL[@]}" -smp 2 -m 2048
        -bios /usr/share/qemu-efi-aarch64/QEMU_EFI.fd
        -drive "file=$img,format=raw,if=none,id=hd0,snapshot=on" -device "virtio-blk-pci,drive=hd0"
        # romfile= (rỗng): không cần efi-virtio.rom (gói ipxe-qemu)
        -netdev user,id=n0 -device "virtio-net-pci,netdev=n0,romfile="
        # RNG ảo: không có thì crng khởi tạo rất chậm/treo (pacman-key --init, sshd...) trên VM TCG
        -device virtio-rng-pci)
      ;;
    *) echo "arch không hỗ trợ: $arch" >&2; return 1 ;;
  esac
}

qemu_direct() {
  local arch=$1 img=$2 kernel=$3 initrd=$4
  [ "$arch" = aarch64 ] || { echo "qemu_direct chỉ hỗ trợ aarch64" >&2; return 1; }
  _aarch64_accel
  QEMU_CMD=(qemu-system-aarch64 -machine virt,gic-version=max "${QEMU_ACCEL[@]}" -smp 2 -m 2048
    -kernel "$kernel" -initrd "$initrd"
    -append "root=/dev/vda3 rw console=ttyAMA0,115200 loglevel=4 systemd.show_status=true random.trust_cpu=on"
    -drive "file=$img,format=raw,if=none,id=hd0,snapshot=on" -device "virtio-blk-pci,drive=hd0"
    -netdev user,id=n0 -device "virtio-net-pci,netdev=n0,romfile="
    -device virtio-rng-pci)
}
