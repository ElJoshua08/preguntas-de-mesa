# Where the Linux app is built. The voice runtime needs glibc 2.38, newer than Debian 12's.
FROM rust:1-trixie
RUN apt-get update && apt-get install -y --no-install-recommends \
    nodejs npm libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev file xdg-utils \
  && npm install -g pnpm@10.34.5 \
  && rustup component add clippy rustfmt \
  && rm -rf /var/lib/apt/lists/*
WORKDIR /src
