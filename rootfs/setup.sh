#!/usr/bin/env bash
# Chạy trong `docker build` (stage final). Biến: VARIANT (cli|gui), TZ
set -euo pipefail

ln -sf "/usr/share/zoneinfo/${TZ:-UTC}" /etc/localtime
sed -i 's/^#\(en_US.UTF-8 UTF-8\)/\1/' /etc/locale.gen
locale-gen
echo 'LANG=en_US.UTF-8' > /etc/locale.conf
echo 'KEYMAP=us' > /etc/vconsole.conf
echo 'arch-duco' > /etc/hostname

rm -f /.keep
if [ "$VARIANT" = gui ]; then chmod +x /etc/skel/Desktop/*.desktop; fi
useradd -m -G wheel -s /bin/bash miner
echo 'root:duco' | chpasswd
echo 'miner:miner' | chpasswd
echo '%wheel ALL=(ALL:ALL) ALL' > /etc/sudoers.d/10-wheel
chmod 440 /etc/sudoers.d/10-wheel

chmod 755 /usr/local/sbin/duco-firstboot /usr/local/bin/duco_rust_miner
chmod 644 /etc/duco-miner/config.yml

units=(NetworkManager NetworkManager-wait-online systemd-timesyncd duco-firstboot duco-miner)
if [ "$VARIANT" = gui ]; then units+=(lightdm); fi
systemctl enable "${units[@]}"

# Kernel + initramfs "generic" (không autodetect) để boot được trên mọi máy.
# Hook mkinitcpio đã bị tắt lúc cài gói, nên tự copy kernel và dựng initramfs ở đây.
rm -f /etc/pacman.d/hooks/90-mkinitcpio-install.hook /etc/pacman.d/hooks/60-mkinitcpio-remove.hook
kver=
for d in /usr/lib/modules/*/; do
  [ "$(cat "${d}pkgbase" 2>/dev/null)" = linux ] && kver=$(basename "$d")
done
[ -n "$kver" ] || { echo "không tìm thấy kernel 'linux' trong /usr/lib/modules" >&2; exit 1; }
install -Dm644 "/usr/lib/modules/$kver/vmlinuz" /boot/vmlinuz-linux
mkdir -p /etc/mkinitcpio.d
cat > /etc/mkinitcpio.d/linux.preset <<'PRESET'
ALL_kver="/boot/vmlinuz-linux"
PRESETS=('default')
default_image="/boot/initramfs-linux.img"
PRESET
mkinitcpio -p linux
test -s /boot/vmlinuz-linux && test -s /boot/initramfs-linux.img

# mỗi máy tự tạo machine-id và keyring riêng ở lần boot đầu
: > /etc/machine-id
rm -rf /etc/pacman.d/gnupg

rm -rf /var/cache/pacman/pkg/* /var/log/* /tmp/* /var/tmp/* /usr/share/doc /usr/share/man /usr/share/info
