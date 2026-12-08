# Server image: build the release binary, run on a slim base.
# Migrations are embedded at compile time (sqlx::migrate!), so the runtime image
# needs only the binary + CA certs.
FROM rust:1-bookworm AS build
WORKDIR /app
COPY . .
RUN cargo build --release -p plan0-server

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /app/target/release/plan0-server /usr/local/bin/plan0-server
ENV BIND_ADDR=0.0.0.0:8080
EXPOSE 8080
CMD ["plan0-server"]
