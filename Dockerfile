# The app without its window, for a server. README.md says how to run it.

FROM node:24-slim AS window
WORKDIR /app
RUN npm install --global pnpm@10
COPY package.json pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY index.html tsconfig.json tsconfig.node.json vite.config.ts ./
COPY src src
COPY dev dev
RUN pnpm build

FROM rust:1-slim-trixie AS core
WORKDIR /app
RUN apt-get update && apt-get install --yes --no-install-recommends gcc libc6-dev
COPY src-tauri src-tauri
RUN cargo build --manifest-path src-tauri/Cargo.toml --release --locked --package ytdlp-core --bin offstream-cli

FROM debian:trixie-slim
RUN apt-get update \
  && apt-get install --yes --no-install-recommends ca-certificates ffmpeg gallery-dl tzdata \
  && rm -rf /var/lib/apt/lists/* \
  && useradd --uid 1000 --create-home app \
  && install --directory --owner app /data /downloads
COPY --from=core /app/src-tauri/target/release/offstream-cli /usr/local/bin/
COPY --from=window /app/dist /window
USER app
VOLUME ["/data", "/downloads"]
EXPOSE 8765
ENTRYPOINT ["offstream-cli"]
CMD ["serve", "--data", "/data", "--to", "/downloads", "--pages", "/window"]
