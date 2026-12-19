FROM rust:1-bookworm AS build

WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY templates ./templates
RUN cargo build --release --locked

FROM debian:bookworm-slim

WORKDIR /app
COPY --from=build /app/target/release/gtnh-webui /usr/local/bin/gtnh-webui
ENV WEBUI_DB=/data/webui.sqlite
EXPOSE 8787 8686
CMD ["gtnh-webui"]
