FROM node:20-bookworm-slim AS frontend-builder
WORKDIR /src/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY frontend/ ./
RUN CASCADE_DIST_DIR=/app/static npm run build

FROM rust:1.85-slim-bookworm AS backend-builder
WORKDIR /src/backend
COPY backend/Cargo.toml ./
RUN mkdir -p src && printf 'fn main() {}\n' > src/main.rs && printf '' > src/lib.rs && \
    CARGO_TARGET_DIR=/tmp/cargo-target cargo build --release --bin cascade-server && \
    rm -rf src
COPY backend/src ./src
RUN mkdir -p /app && touch src/main.rs src/lib.rs && \
    CARGO_TARGET_DIR=/tmp/cargo-target cargo build --release --bin cascade-server && \
    cp /tmp/cargo-target/release/cascade-server /app/cascade-server

FROM node:20-bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends \
    bubblewrap ca-certificates curl git python3 chromium fonts-liberation fonts-noto-core && \
    curl -fsSL -o /tmp/docker.tgz "https://download.docker.com/linux/static/stable/$(uname -m)/docker-27.5.1.tgz" && \
    tar xzf /tmp/docker.tgz --strip-components=1 -C /usr/local/bin docker/docker && rm -f /tmp/docker.tgz && \
    rm -rf /var/lib/apt/lists/*
RUN npm install -g @anthropic-ai/claude-code @openai/codex && \
    npm cache clean --force
# Bộ cài chính thức của agy (tự kiểm SHA-512). Máy có sẵn /root/.local/bin/agy thì bản đó đứng trước trong PATH.
RUN curl -fsSL -o /tmp/agy-install.sh https://antigravity.google/cli/install.sh && \
    bash /tmp/agy-install.sh --dir /usr/local/bin && /usr/local/bin/agy --version && \
    rm -f /tmp/agy-install.sh
COPY --from=backend-builder /app/cascade-server /usr/local/bin/cascade-server
COPY --from=frontend-builder /app/static /app/static
COPY backend/scripts /app/scripts
RUN ln -s /app/scripts/cascade-login /usr/local/bin/cascade-login \
 && ln -s /app/scripts/cascade-login-menu /usr/local/bin/cascade-login-menu
COPY seed /app/seed
ENV HOME=/root \
    CASCADE_MCP_SCRIPT=/app/scripts/cascade_context_mcp.py \
    CASCADE_PORT=8098 \
    CASCADE_DATA_DIR=/data \
    CASCADE_WORKSPACE_ROOT=/workspace \
    CASCADE_STATIC_DIR=/app/static \
    CASCADE_DIST_DIR=/app/static \
    CASCADE_COOKIE_SECURE=false \
    CLAUDE_HOME=/root/.claude \
    CODEX_HOME=/root/.codex \
    PATH="/root/.local/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
WORKDIR /workspace
EXPOSE 8098
HEALTHCHECK --interval=30s --timeout=5s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8098/api/health >/dev/null || exit 1
CMD ["cascade-server"]
