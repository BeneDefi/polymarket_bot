# Stage 1: Build
FROM rust:1.81-slim as builder
WORKDIR /usr/src/polyarb

# Install build dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    build-essential \
    cmake \
    && rm -rf /var/lib/apt/lists/*

# Copy source code
COPY . .

# Build with optimizations
ENV RUSTFLAGS="-C target-cpu=native -C opt-level=3 -C codegen-units=1"
RUN cargo build --release

# Stage 2: Runtime
FROM debian:bookworm-slim

# Create non-root user for security
RUN groupadd -r polyarb && useradd -r -g polyarb polyarb

# Install runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl-dev \
    curl \
    && rm -rf /var/lib/apt/lists/*

# Create app directory
WORKDIR /opt/polyarb

# Copy binary
COPY --from=builder /usr/src/polyarb/target/release/engine /usr/local/bin/polyarb-engine

# Copy configuration files
COPY .env.example .env
COPY polyarb.service /etc/systemd/system/

# Create directories for logs and data
RUN mkdir -p /opt/polyarb/logs /opt/polyarb/data && \
    chown -R polyarb:polyarb /opt/polyarb

# Set permissions
RUN chmod +x /usr/local/bin/polyarb-engine

# Switch to non-root user
USER polyarb

# Health check
HEALTHCHECK --interval=30s --timeout=10s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:3001/health || exit 1

# Expose port
EXPOSE 3001

# Environment variables
ENV RUST_LOG=info
ENV ENGINE_PORT=3001

# Run the application
CMD ["polyarb-engine"]
