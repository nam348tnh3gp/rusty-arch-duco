# 🐧 Rusty Arch Duco

Image Arch Linux (UEFI + BIOS) có sẵn miner Duino-Coin viết bằng Rust, build tự động bằng GitHub Actions.

## Tải về
Hướng dẫn đầy đủ (EN + VI, gồm aarch64): [`docs/index.html`](docs/index.html).

**Releases** → chọn `arch-duco-cli.img.xz` (terminal, ~4 GB sau giải nén) hoặc `arch-duco-gui.img.xz` (Xfce, ~8 GB).
Ghi ra USB/ổ đĩa bằng balenaEtcher / Rufus / `dd`. Phân vùng gốc **tự mở rộng** ra hết đĩa ở lần boot đầu.

## Dùng
| | |
|---|---|
| Tài khoản | `root / duco`, `miner / miner` — **đổi bằng `passwd`** |
| Lần boot đầu | **GUI:** bấm shortcut **DuinoCoin Miner (log)** trên desktop · **CLI:** chạy `arch-duco-setup` → nhập tài khoản, mining key... (EN + VI) |
| Miner | chạy nền bằng systemd: `duco-miner-log` hoặc `journalctl -fu duco-miner` |
| Cài đặt lại | `arch-duco-setup` (hiện đúng màn hình first setup của miner), cấu hình lưu ở `/var/lib/duco-miner/Settings.toml` |
| SSH | mặc định **tắt**. Tạo file rỗng tên `ssh` trong phân vùng EFI để bật |
| GUI đen màn hình | GRUB → "Arch Linux (text mode)" |
| Đăng nhập GUI | tự đăng nhập user `miner`; nếu hiện màn hình LightDM, dùng `miner` / `miner` (LightDM **không cho** đăng nhập root) |

> Image **không** đóng sẵn tài khoản nào: miner chỉ chạy sau khi người dùng nhập thông tin ở first setup.

## aarch64 (chạy thử trong Termux)
Chỉ có bản CLI, rootfs từ [Arch Linux ARM](https://archlinuxarm.org). Tải từ Releases: `arch-duco-aarch64-cli.img.xz`,
`arch-duco-aarch64-cli-kernel`, `arch-duco-aarch64-cli-initramfs.img`, `run-termux.sh`. Trong Termux:

```bash
pkg install -y qemu-system-aarch64-headless xz-utils
bash run-termux.sh arch-duco-aarch64-cli.img.xz arch-duco-aarch64-cli-kernel arch-duco-aarch64-cli-initramfs.img 1024
```
Boot trực tiếp kernel (không cần firmware UEFI). Không có KVM nên chạy bằng giả lập, boot mất vài phút. Thoát: `Ctrl+A` rồi `X`.

## Build rootfs (mới, đơn giản)
Rootfs giờ là một `Dockerfile`, không còn heredoc lồng heredoc trong YAML:

```bash
# 1. rootfs (cli | gui) -> rootfs.tar
docker buildx build -f rootfs/Dockerfile --build-arg VARIANT=cli --output type=tar,dest=rootfs.tar .
#    aarch64 (chạy trên máy ARM): thêm --build-arg ARCH=aarch64 --build-arg BASE=alarm-base
# 2. ảnh đĩa (cần root + gdisk dosfstools grub-pc-bin grub-efi-amd64-bin)
sudo bash scripts/make-image.sh rootfs.tar arch-duco.img 4G   # aarch64: sudo env ARCH=aarch64 bash ...
```

`rootfs.tar` dùng được luôn cho WSL: `wsl --import ArchDuco C:\wsl\duco rootfs.tar`.

```
rootfs/Dockerfile        build miner (Rust) + Arch rootfs, có layer cache
rootfs/packages/*.txt    danh sách gói (sửa ở đây để thêm/bớt gói)
rootfs/overlay*/         file được chép nguyên vào image (service, motd, lightdm...)
rootfs/setup.sh          user, locale, enable service, initramfs
scripts/make-image.sh    phân vùng + giải nén + GRUB -> .img
.github/workflows/       build.yml (matrix cli/gui + smoke test QEMU + release), test.yml
miner/                   miner Rust (Arch-Duco PC Miner, có wizard first setup)
```

## Miner
Lần đầu chạy miner hỏi: username, mining key, intensity, threads, start difficulty, rig name rồi lưu `Settings.toml`
(thư mục: `$DUCO_DATA_DIR`, trong image là `/var/lib/duco-miner`). `arch-duco-miner --setup` chỉ chạy phần cài đặt rồi thoát.
Service `duco-miner` chỉ khởi động khi đã có `Settings.toml`.

MIT License · https://github.com/nam348tnh3gp
