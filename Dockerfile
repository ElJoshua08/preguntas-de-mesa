FROM node:24-slim AS web
RUN npm install -g pnpm@10.34.5
WORKDIR /src
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
COPY app/package.json app/
RUN pnpm install --frozen-lockfile
COPY app app
RUN pnpm --dir app build

FROM rust:1-slim AS server
RUN apt-get update && apt-get install -y --no-install-recommends gcc libc6-dev
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY plugins plugins
COPY app/src-tauri app/src-tauri
COPY content content
RUN cargo build --release --locked -p server

FROM debian:trixie-slim
COPY --from=server /src/target/release/server /usr/local/bin/server
COPY --from=web /src/app/dist /srv/web
ENV WEB_DIR=/srv/web LISTEN=0.0.0.0:8787
EXPOSE 8787
USER nobody
CMD ["server"]
