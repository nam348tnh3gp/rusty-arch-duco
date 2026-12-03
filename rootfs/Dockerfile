# syntax=docker/dockerfile:1.7
#
# Build rootfs:  docker buildx build -f rootfs/Dockerfile --build-arg VARIANT=cli \
#                  --output type=tar,dest=rootfs.tar .
# VARIANT = cli | gui
ARG VARIANT=cli

############ 1. Miner (biên dịch bằng Rust, không cần Rust trong image cuối) ############
FROM rust:1-slim-bookworm AS miner
WORKDIR /src
COPY miner/Cargo.toml miner/Cargo.lock ./
# Layer cache cho dependencies: chỉ build lại khi Cargo.toml/lock đổi
RUN mkdir src && echo 'fn main(){}' > src/main.rs \
 && cargo build --release --locked \
 && rm -rf src target/release/duco_rust_miner target/release/deps/duco_rust_miner*
COPY miner/src ./src
RUN cargo build --release --locked

############ 2. Arch base ############
FROM archlinux:latest AS base
# Không dựng initramfs sau mỗi gói; sẽ dựng đúng 1 lần ở cuối
RUN mkdir -p /etc/pacman.d/hooks \
 && ln -s /dev/null /etc/pacman.d/hooks/90-mkinitcpio-install.hook \
 && ln -s /dev/null /etc/pacman.d/hooks/60-mkinitcpio-remove.hook \
 && sed -i 's/^#\?ParallelDownloads.*/ParallelDownloads = 8/' /etc/pacman.conf
COPY rootfs/packages/base.txt /tmp/pkgs.txt
RUN pacman -Syu --noconfirm --needed $(grep -v '^#' /tmp/pkgs.txt) \
 && rm -rf /var/cache/pacman/pkg/* /tmp/pkgs.txt

############ 3. Biến thể ############
FROM base AS cli-pkgs

FROM base AS gui-pkgs
COPY rootfs/packages/gui.txt /tmp/pkgs.txt
RUN pacman -S --noconfirm --needed $(grep -v '^#' /tmp/pkgs.txt) \
 && rm -rf /var/cache/pacman/pkg/* /tmp/pkgs.txt

############ 4. Cấu hình cuối ############
FROM ${VARIANT}-pkgs AS final
ARG VARIANT
ARG TZ=Asia/Ho_Chi_Minh
COPY rootfs/overlay/ /
COPY rootfs/overlay-${VARIANT}/ /
COPY miner/config.yml /etc/duco-miner/config.yml
COPY --from=miner /src/target/release/duco_rust_miner /usr/local/bin/duco_rust_miner
COPY rootfs/setup.sh /tmp/setup.sh
RUN VARIANT=${VARIANT} TZ=${TZ} bash /tmp/setup.sh && rm -f /tmp/setup.sh
