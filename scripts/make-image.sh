#!/usr/bin/env bash
# Tạo ảnh đĩa boot được (GPT, UEFI + BIOS) từ một rootfs tar.
#
#   sudo [ARCH=aarch64] [EXTRACT_DIR=dir] scripts/make-image.sh rootfs.tar arch-duco.img [4G]
#
# ARCH=x86_64 (mặc định): GPT, BIOS + UEFI.   ARCH=aarch64: GPT, UEFI (arm64-efi).
# EXTRACT_DIR: chép thêm kernel + initramfs ra thư mục này (để boot trực tiếp bằng QEMU -kernel).
# Cần: sgdisk (gdisk), dosfstools, e2fsprogs, grub-install + grub-pc-bin + grub-efi-amd64-bin
set -euo pipefail

ROOTFS=${1:?cách dùng: $0 <rootfs.tar> <out.img> [kích thước, mặc định 4G]}
IMG=${2:?cách dùng: $0 <rootfs.tar> <out.img> [kích thước]}
SIZE=${3:-4G}
EFI_SIZE=${EFI_SIZE:-256M}
ARCH=${ARCH:-x86_64}
case "$ARCH" in
  x86_64)  KERNEL=/boot/vmlinuz-linux; CONSOLE="console=ttyS0,115200n8 console=tty0"; EFI_TARGET=x86_64-efi ;;
  aarch64) KERNEL=/boot/Image;         CONSOLE="console=ttyAMA0,115200 console=tty0"; EFI_TARGET=arm64-efi ;;
  *) echo "ARCH không hỗ trợ: $ARCH" >&2; exit 1 ;;
esac
HERE=$(cd "$(dirname "$0")" && pwd)
CONFIG_SRC=${CONFIG_SRC:-$HERE/../miner/config.yml}

[ "$(id -u)" -eq 0 ] || { echo "cần chạy bằng root (sudo)" >&2; exit 1; }
for t in sgdisk losetup mkfs.vfat mkfs.ext4 blkid tar grub-install truncate e2fsck; do
  command -v "$t" >/dev/null || { echo "thiếu lệnh: $t" >&2; exit 1; }
done

MNT=$(mktemp -d)
LOOP=
cleanup() {
  set +e
  mountpoint -q "$MNT/boot/efi" && umount "$MNT/boot/efi"
  mountpoint -q "$MNT" && umount "$MNT"
  [ -n "$LOOP" ] && losetup -d "$LOOP"
  rmdir "$MNT" 2>/dev/null
}
trap cleanup EXIT

echo "==> Tạo $IMG ($SIZE, sparse)"
rm -f "$IMG"
truncate -s "$SIZE" "$IMG"
sgdisk -o \
  -n "1:0:+$EFI_SIZE" -t 1:ef00 -c 1:EFI \
  -n 2:0:+1M          -t 2:ef02 -c 2:BIOS-boot \
  -n 3:0:0            -t 3:8300 -c 3:root \
  -A 3:set:2 "$IMG" >/dev/null

LOOP=$(losetup --find --show --partscan "$IMG")
udevadm settle 2>/dev/null || true
for _ in $(seq 50); do [ -b "${LOOP}p3" ] && break; sleep 0.1; done
[ -b "${LOOP}p3" ] || { echo "không thấy ${LOOP}p3" >&2; exit 1; }

echo "==> Format"
mkfs.vfat -F 32 -n DUCO-EFI "${LOOP}p1" >/dev/null
mkfs.ext4 -q -F -m 1 -L duco-root -E lazy_itable_init=1,lazy_journal_init=1,nodiscard "${LOOP}p3"
ROOT_UUID=$(blkid -s UUID -o value "${LOOP}p3")
EFI_UUID=$(blkid -s UUID -o value "${LOOP}p1")

echo "==> Giải nén rootfs"
mount "${LOOP}p3" "$MNT"
mkdir -p "$MNT/boot/efi"
mount "${LOOP}p1" "$MNT/boot/efi"
tar --numeric-owner --xattrs --xattrs-include='*' --acls -xpf "$ROOTFS" -C "$MNT"
mkdir -p "$MNT/boot/efi" "$MNT/boot/grub"

cat > "$MNT/etc/fstab" <<FSTAB
UUID=$ROOT_UUID  /          ext4  rw,relatime  0 1
UUID=$EFI_UUID   /boot/efi  vfat  rw,relatime,fmask=0022,dmask=0022,iocharset=iso8859-1,nofail,x-systemd.device-timeout=30s  0 2
FSTAB

echo "==> GRUB ($ARCH, cài từ máy host, không cần chroot)"
if [ "$ARCH" = x86_64 ]; then
  grub-install --target=i386-pc --boot-directory="$MNT/boot" \
    --modules="part_gpt part_msdos ext2" --recheck --no-floppy "$LOOP" >/dev/null
fi
grub-install --target="$EFI_TARGET" --efi-directory="$MNT/boot/efi" \
  --boot-directory="$MNT/boot" --modules="part_gpt part_msdos ext2 fat" \
  --removable --no-nvram --no-uefi-secure-boot --recheck >/dev/null
if [ ! -s "$MNT$KERNEL" ] || [ ! -s "$MNT/boot/initramfs-linux.img" ]; then
  echo "thiếu $KERNEL hoặc initramfs trong rootfs" >&2; exit 1
fi

# grub.cfg tĩnh: không cần grub-mkconfig / os-prober, luôn đúng UUID
# console=tty0 đặt SAU CÙNG để log của systemd hiện trên màn hình; serial vẫn nhận kernel log + getty
KARGS="root=UUID=$ROOT_UUID rw loglevel=4 $CONSOLE systemd.show_status=true"
cat > "$MNT/boot/grub/grub.cfg" <<GRUBCFG
set timeout=3
set default=0
insmod part_gpt
insmod ext2

menuentry "Arch Linux" {
  search --no-floppy --fs-uuid --set=root $ROOT_UUID
  linux $KERNEL $KARGS
  initrd /boot/initramfs-linux.img
}
menuentry "Arch Linux (text mode)" {
  search --no-floppy --fs-uuid --set=root $ROOT_UUID
  linux $KERNEL $KARGS systemd.unit=multi-user.target
  initrd /boot/initramfs-linux.img
}
GRUBCFG

# Phòng hờ: nếu máy host dùng ảnh GRUB đã ký (Ubuntu), nó đọc config này trên ESP
mkdir -p "$MNT/boot/efi/EFI/BOOT"
cat > "$MNT/boot/efi/EFI/BOOT/grub.cfg" <<EFICFG
search --no-floppy --fs-uuid --set=root $ROOT_UUID
set prefix=(\$root)/boot/grub
configfile (\$root)/boot/grub/grub.cfg
EFICFG

# File người dùng sửa được từ Windows sau khi ghi đĩa
install -m 0644 "$CONFIG_SRC" "$MNT/boot/efi/duco-config.yml"
cat > "$MNT/boot/efi/README.txt" <<'README'
duco-config.yml : cấu hình miner (username, mining_key, ...). Sửa rồi khởi động lại máy.
ssh             : tạo file rỗng tên "ssh" ở đây để bật SSH ở lần boot kế tiếp.
README

if [ -n "${EXTRACT_DIR:-}" ]; then
  mkdir -p "$EXTRACT_DIR"
  cp "$MNT$KERNEL" "$EXTRACT_DIR/kernel"
  cp "$MNT/boot/initramfs-linux.img" "$EXTRACT_DIR/initramfs.img"
fi

sync
umount "$MNT/boot/efi"
umount "$MNT"
e2fsck -fn "${LOOP}p3" >/dev/null
echo "==> Xong: $IMG"
