# Multi-stage Dockerfile for PolyArb Frontend + Backend

# Stage 1: Build Backend (Rust)
FROM rust:1.81-slim as backend-builder
WORKDIR /usr/src/polyarb

# Install build dependencies for backend
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    build-essential \
    cmake \
    && rm -rf /var/lib/apt/lists/*

# Copy backend source code
COPY engine/ ./engine/

# Build backend with optimizations
WORKDIR /usr/src/polyarb/engine
ENV RUSTFLAGS="-C target-cpu=native -C opt-level=3 -C codegen-units=1"
RUN cargo build --release

# Stage 2: Build Frontend (Node.js)
FROM node:18-alpine as frontend-builder
WORKDIR /usr/src/polyarb

# Copy frontend source code
COPY package*.json ./
COPY src/ ./src/
COPY public/ ./public/
COPY next.config.ts ./
COPY tsconfig.json ./
COPY components.json ./
COPY postcss.config.mjs ./

# Install dependencies and build frontend
RUN npm ci --only=production && npm run build

# Stage 3: Production Runtime
FROM node:18-alpine as production

# Install runtime dependencies
RUN apk add --no-cache \
    curl \
    ca-certificates \
    && rm -rf /var/cache/apk/*

# Create non-root user for security
RUN addgroup -g 1001 -S polyarb && \
    adduser -S polyarb -u 1001

# Create app directory
WORKDIR /opt/polyarb

# Copy frontend build
COPY --from=frontend-builder --chown=polyarb:polyarb /usr/src/polyarb/.next/standalone ./
COPY --from=frontend-builder --chown=polyarb:polyarb /usr/src/polyarb/.next/static ./.next/static/
COPY --from=frontend-builder --chown=polyarb:polyarb /usr/src/polyarb/public ./public/

# Copy backend binary
COPY --from=backend-builder --chown=polyarb:polyarb /usr/src/polyarb/engine/target/release/engine ./backend/engine

# Copy configuration files
COPY --chown=polyarb:polyarb engine/.env.example ./.env
COPY --chown=polyarb:polyarb engine/polyarb.service ./docker/

# Create directories for logs and data
RUN mkdir -p /opt/polyarb/logs /opt/polyarb/data /opt/polyarb/docker && \
    chown -R polyarb:polyarb /opt/polyarb

# Set permissions
RUN chmod +x /opt/polyarb/backend/engine

# Switch to non-root user
USER polyarb

# Health check
HEALTHCHECK --interval=30s --timeout=10s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:3000/health || exit 1

# Expose ports
EXPOSE 3000

# Environment variables
ENV NODE_ENV=production
ENV PORT=3000
ENV ENGINE_PORT=3001

# Start script
COPY --chown=polyarb:polyarb docker/start.sh ./start.sh
RUN chmod +x ./start.sh

CMD ["./start.sh"]
