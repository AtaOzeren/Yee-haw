#!/bin/sh
# Installs what building Yee-haw needs on Ubuntu and Debian, besides rustup and Node.js.
set -eu

sudo apt-get update
sudo apt-get install --yes \
    build-essential \
    curl \
    file \
    libayatana-appindicator3-dev \
    librsvg2-dev \
    libssl-dev \
    libwebkit2gtk-4.1-dev \
    libxdo-dev \
    patchelf \
    pkg-config \
    wget \
    xdg-utils
