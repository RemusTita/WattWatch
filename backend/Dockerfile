# AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
# WattWatch backend image. Build from the repository root (the fixtures folder
# sits next to backend/):  docker build -f backend/Dockerfile -t wattwatch-backend .

FROM rust:1-slim-bookworm AS build
WORKDIR /src/backend
# Build the dependencies first so code changes do not rebuild them.
COPY backend/Cargo.toml backend/Cargo.lock ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs && touch src/lib.rs \
    && cargo build --release --locked \
    && rm -rf src
COPY backend/migrations ./migrations
COPY backend/src ./src
# touch so cargo sees the real sources as newer than the placeholder build.
RUN touch src/main.rs src/lib.rs && cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates tzdata \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --home-dir /app wattwatch
WORKDIR /app
COPY --from=build /src/backend/target/release/wattwatch /usr/local/bin/wattwatch
COPY backend/config.toml ./config.toml
COPY fixtures ./fixtures
COPY backend/docker/entrypoint.sh /usr/local/bin/entrypoint.sh
RUN mkdir -p data && chown -R wattwatch:wattwatch /app && chmod +x /usr/local/bin/entrypoint.sh

# config.toml points at ../fixtures (the layout in the repo); here they live in /app.
ENV WATTWATCH__SOURCE__FIXTURES_DIR=/app/fixtures \
    WATTWATCH__DATABASE__PATH=/app/data/wattwatch.db \
    ADMIN_USERNAME=admin \
    SEED_MONTHS=12

USER wattwatch
# The server shuts down cleanly on Ctrl+C (SIGINT); Docker's default SIGTERM
# would be ignored and the container killed after 10 seconds.
STOPSIGNAL SIGINT
VOLUME ["/app/data"]
EXPOSE 8080
ENTRYPOINT ["entrypoint.sh"]
