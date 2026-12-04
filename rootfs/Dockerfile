# syntax=docker/dockerfile:1.7
#
# Build rootfs:  docker buildx build -f rootfs/Dockerfile --build-arg VARIANT=cli \
#                  --output type=tar,dest=rootfs.tar .
# VARIANT = cli | gui      ARCH = x86_64 | aarch64
#   aarch64: --build-arg ARCH=aarch64 --build-arg BASE=alarm-base  (chạy trên máy/runner ARM)
ARG VARIANT=cli
ARG ARCH=x86_64
ARG BASE=archlinux:latest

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

############ 2a. Arch Linux ARM base (chỉ dùng khi BASE=alarm-base) ############
FROM debian:bookworm-slim AS alarm-fetch
ARG ALARM_URL=http://os.archlinuxarm.org/os/ArchLinuxARM-aarch64-latest.tar.gz
RUN apt-get update && apt-get install -y --no-install-recommends curl ca-certificates tar \
 && mkdir /rootfs \
 && curl -fL --retry 3 "$ALARM_URL" | tar -xzp --numeric-owner --xattrs --xattrs-include='*' -C /rootfs \
 && rm -f /rootfs/etc/resolv.conf

FROM scratch AS alarm-base
COPY --from=alarm-fetch /rootfs/ /
RUN sed -i '/^CheckSpace/d; /^\[options\]/a DisableSandbox' /etc/pacman.conf \
 && pacman-key --init && pacman-key --populate archlinuxarm

############ 2b. Arch base ############
FROM ${BASE} AS base
ARG ARCH
# Không dựng initramfs sau mỗi gói; sẽ dựng đúng 1 lần ở cuối
RUN mkdir -p /etc/pacman.d/hooks \
 && ln -s /dev/null /etc/pacman.d/hooks/90-mkinitcpio-install.hook \
 && ln -s /dev/null /etc/pacman.d/hooks/60-mkinitcpio-remove.hook \
 && sed -i 's/^#\?ParallelDownloads.*/ParallelDownloads = 8/' /etc/pacman.conf
COPY rootfs/packages/base.txt rootfs/packages/kernel-${ARCH}.txt /tmp/pkgs/
RUN pacman -Syu --noconfirm --needed $(cat /tmp/pkgs/*.txt | grep -v '^#') \
 && rm -rf /var/cache/pacman/pkg/* /tmp/pkgs

############ 3. Biến thể ############
FROM base AS cli-pkgs

FROM base AS gui-pkgs
COPY rootfs/packages/gui.txt /tmp/pkgs.txt
RUN pacman -S --noconfirm --needed $(grep -v '^#' /tmp/pkgs.txt) \
 && rm -rf /var/cache/pacman/pkg/* /tmp/pkgs.txt   # (gui chỉ hỗ trợ x86_64: xf86-video-vesa không có trên ARM)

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
