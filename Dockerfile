# Simple Dockerfile for the parking system
FROM rust:1.75-slim as builder

WORKDIR /app

# Install system dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# Copy source code
COPY . .

# Build the application
RUN cargo build --release

# Runtime image
FROM debian:bookworm-slim

WORKDIR /app

# Install runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    && rm -rf /var/lib/apt/lists/*

# Copy binary
COPY --from=builder /app/target/release/parking-system /usr/local/bin/parking-system

# Create logs directory
RUN mkdir -p /app/logs

# Expose port 3003 (as specified)
EXPOSE 3003

# Set environment
ENV RUST_LOG=info

# Run the application
CMD ["parking-system"]