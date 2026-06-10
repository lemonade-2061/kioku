# Build: podman build -t kioku-server .
# (static/pkg must exist first: wasm-pack build kioku-wasm --target web --out-dir ../static/pkg)
FROM docker.io/library/rust:1-slim-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY kioku-core kioku-core
COPY kioku-cli kioku-cli
COPY kioku-server kioku-server
COPY kioku-wasm kioku-wasm
RUN cargo build --release -p kioku-server

FROM docker.io/library/debian:bookworm-slim
WORKDIR /app
COPY --from=build /src/target/release/kioku-server /usr/local/bin/kioku-server
COPY static static
ENV KIOKU_DATA=/data
ENV KIOKU_STATIC=/app/static
VOLUME /data
EXPOSE 8765
CMD ["kioku-server"]
