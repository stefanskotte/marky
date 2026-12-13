# Marky for Linux: build and test image (GTK4, libadwaita, WebKitGTK 6.0, Xvfb for screenshots).
FROM ubuntu:24.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      build-essential pkg-config curl ca-certificates \
      libgtk-4-dev libadwaita-1-dev libwebkitgtk-6.0-dev libjavascriptcoregtk-6.0-dev \
      xvfb xauth x11-utils xdotool imagemagick bubblewrap dbus-x11 \
      fonts-dejavu fonts-noto-color-emoji adwaita-icon-theme \
    && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable \
    && cargo install --locked cargo-deb cargo-generate-rpm \
    && rm -rf /opt/cargo/registry \
    && chmod -R a+w /opt/cargo /opt/rustup
WORKDIR /src/linux
