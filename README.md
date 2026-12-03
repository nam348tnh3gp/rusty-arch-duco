# 🐧 Rusty Arch Duco

Image Arch Linux (UEFI + BIOS) có sẵn miner Duino-Coin viết bằng Rust, build tự động bằng GitHub Actions.

## Tải về
**Releases** → chọn `arch-duco-cli.img.xz` (terminal, ~4 GB sau giải nén) hoặc `arch-duco-gui.img.xz` (Xfce, ~8 GB).
Ghi ra USB/ổ đĩa bằng balenaEtcher / Rufus / `dd`. Phân vùng gốc **tự mở rộng** ra hết đĩa ở lần boot đầu.

## Dùng
| | |
|---|---|
| Tài khoản | `root / duco`, `miner / miner` — **đổi bằng `passwd`** |
| Miner | chạy nền bằng systemd: `journalctl -fu duco-miner` |
| Cấu hình | sửa `duco-config.yml` trong phân vùng EFI (mở được từ Windows), hoặc `/etc/duco-miner/config.yml`, rồi `sudo systemctl restart duco-miner` |
| SSH | mặc định **tắt**. Tạo file rỗng tên `ssh` trong phân vùng EFI để bật |
| GUI đen màn hình | GRUB → "Arch Linux (text mode)" |

> ⚠️ `miner/config.yml` trong repo là cấu hình **mặc định đóng vào image**. Hãy đặt `username` / `mining_key` của bạn
> (hoặc ghi rõ cho người tải) trước khi phát hành, vì ai không sửa sẽ đào về tài khoản này.

## Build rootfs (mới, đơn giản)
Rootfs giờ là một `Dockerfile`, không còn heredoc lồng heredoc trong YAML:

```bash
# 1. rootfs (cli | gui) -> rootfs.tar
docker buildx build -f rootfs/Dockerfile --build-arg VARIANT=cli --output type=tar,dest=rootfs.tar .
# 2. ảnh đĩa (cần root + gdisk dosfstools grub-pc-bin grub-efi-amd64-bin)
sudo bash scripts/make-image.sh rootfs.tar arch-duco.img 4G
```

`rootfs.tar` dùng được luôn cho WSL: `wsl --import ArchDuco C:\wsl\duco rootfs.tar`.

```
rootfs/Dockerfile        build miner (Rust) + Arch rootfs, có layer cache
rootfs/packages/*.txt    danh sách gói (sửa ở đây để thêm/bớt gói)
rootfs/overlay*/         file được chép nguyên vào image (service, motd, lightdm...)
rootfs/setup.sh          user, locale, enable service, initramfs
scripts/make-image.sh    phân vùng + giải nén + GRUB -> .img
.github/workflows/       build.yml (matrix cli/gui + smoke test QEMU + release), test.yml
miner/                   miner Rust (thread thường, không tokio)
```

## Miner
`username`, `mining_key`, `difficulty`, `rig_identifier`, `thread_count` (`0` = tất cả nhân CPU).
Thứ tự tìm config: tham số dòng lệnh → `$DUCO_CONFIG` → `/boot/efi/duco-config.yml` → `/etc/duco-miner/config.yml` → `./config.yml`.
`DUCO_VERBOSE=1` để in từng share.

MIT License · https://github.com/nam348tnh3gp
