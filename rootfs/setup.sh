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
# Arch Linux ARM có sẵn user/dịch vụ mặc định (alarm/alarm, sshd bật): dọn đi
userdel -r alarm 2>/dev/null || true
rm -f /etc/ssh/ssh_host_*_key* /etc/systemd/network/*.network
systemctl disable sshd.service systemd-networkd.service systemd-resolved.service 2>/dev/null || true
useradd -m -G wheel -s /bin/bash miner
if [ "$VARIANT" = gui ]; then
  groupadd -rf autologin
  groupadd -rf nopasswdlogin
  usermod -aG autologin,nopasswdlogin miner
fi
echo 'root:duco' | chpasswd
echo 'miner:miner' | chpasswd
echo '%wheel ALL=(ALL:ALL) ALL' > /etc/sudoers.d/10-wheel
chmod 440 /etc/sudoers.d/10-wheel
# cho phép arch-duco-setup khởi động lại miner mà không hỏi mật khẩu
echo 'miner ALL=(root) NOPASSWD: /usr/bin/systemctl restart duco-miner' > /etc/sudoers.d/20-duco-miner
chmod 440 /etc/sudoers.d/20-duco-miner

chmod 755 /usr/local/sbin/duco-firstboot /usr/local/bin/arch-duco-miner /usr/local/bin/arch-duco-setup /usr/local/bin/duco-miner-log
if [ "$VARIANT" = gui ]; then chmod 755 /usr/local/bin/duco-first-login; fi
# thư mục lưu Settings.toml của miner (do `arch-duco-setup` tạo ra)
install -d -o miner -g miner -m 0755 /var/lib/duco-miner

units=(NetworkManager NetworkManager-wait-online systemd-timesyncd duco-firstboot duco-miner)
if [ "$VARIANT" = gui ]; then units+=(lightdm); fi
systemctl enable "${units[@]}"

# Kernel + initramfs "generic" (không autodetect) để boot được trên mọi máy.
# Hook mkinitcpio đã bị tắt lúc cài gói, nên tự chuẩn bị kernel và dựng initramfs ở đây.
rm -f /etc/pacman.d/hooks/90-mkinitcpio-install.hook /etc/pacman.d/hooks/60-mkinitcpio-remove.hook
pkgbase=; kver=
for d in /usr/lib/modules/*/; do
  [ -d "$d" ] || continue
  kver=$(basename "$d")
  [ -f "${d}pkgbase" ] && pkgbase=$(cat "${d}pkgbase")
done
if [ -z "$kver" ]; then
  echo "không tìm thấy kernel trong /usr/lib/modules:" >&2; ls -la /usr/lib/modules /boot >&2; exit 1
fi
if [ -f /boot/Image ]; then            # Arch Linux ARM (aarch64): gói đã đặt sẵn /boot/Image
  kimg=/boot/Image
  [ -n "$pkgbase" ] || pkgbase=$(pacman -Qqo /boot/Image 2>/dev/null || echo linux-aarch64)
else                                   # Arch x86_64: tự copy vmlinuz như hook vẫn làm
  kimg=/boot/vmlinuz-linux
  [ -n "$pkgbase" ] || pkgbase=linux
  install -Dm644 "/usr/lib/modules/$kver/vmlinuz" "$kimg"
fi
echo "kernel: pkgbase=$pkgbase kver=$kver image=$kimg"
mkdir -p /etc/mkinitcpio.d
cat > "/etc/mkinitcpio.d/${pkgbase}.preset" <<PRESET
ALL_kver="$kimg"
PRESETS=('default')
default_image="/boot/initramfs-linux.img"
PRESET
mkinitcpio -k "$kver" -g /boot/initramfs-linux.img
test -s "$kimg" && test -s /boot/initramfs-linux.img

# mỗi máy tự tạo machine-id và keyring riêng ở lần boot đầu
: > /etc/machine-id
rm -rf /etc/pacman.d/gnupg

rm -rf /var/cache/pacman/pkg/* /var/log/* /tmp/* /var/tmp/* /usr/share/doc /usr/share/man /usr/share/info
