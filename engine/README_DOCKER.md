# Docker Deployment Guide

## Overview

This guide covers deploying the PolyArb Engine using Docker containers with production-grade security, monitoring, and observability.

## Prerequisites

- Docker 20.10+
- Docker Compose 2.0+
- At least 4GB RAM
- 10GB+ disk space

## Quick Start

### 1. Environment Setup

Copy the example environment file:
```bash
cp .env.example .env
```

Edit `.env` with your production values:
```bash
# Required
ENGINE_API_KEY=your_secure_api_key_here
POLYGON_RPC_URL=https://polygon-rpc.com
EXECUTOR_PRIVATE_KEY=0x...

# Optional
POLYMARKET_API_KEY=your_polymarket_key
POLYMARKET_SECRET=your_polymarket_secret
POLYMARKET_PASSPHRASE=your_passphrase

# Database (if using PostgreSQL)
POSTGRES_DB=polyarb
POSTGRES_USER=polyarb
POSTGRES_PASSWORD=secure_db_password

# Grafana (if using)
GRAFANA_PASSWORD=secure_grafana_password
```

### 2. Build and Run

```bash
# Build and start all services
docker-compose up -d

# Check status
docker-compose ps

# View logs
docker-compose logs -f polyarb-engine
```

### 3. Verify Deployment

```bash
# Health check
curl http://localhost:3001/health

# API test
curl -H "x-api-key: your_api_key" http://localhost:3001/stats
```

## Services

### Core Engine (`polyarb-engine`)
- **Port**: 3001
- **Health**: `/health` endpoint
- **Security**: Non-root user, limited capabilities
- **Logging**: Structured JSON logs to `/opt/polyarb/logs`

### Redis Cache (`polyarb-redis`)
- **Port**: 6379
- **Purpose**: Caching market data, opportunities, sessions
- **Memory Limit**: 256MB
- **Policy**: LRU eviction

### PostgreSQL (`polyarb-postgres`)
- **Port**: 5432
- **Purpose**: Audit logs, metrics storage
- **Persistence**: Docker volume
- **Initialization**: Custom init script support

### Prometheus (`polyarb-prometheus`)
- **Port**: 9090
- **Purpose**: Metrics collection and storage
- **Retention**: 200 hours
- **Configuration**: Custom prometheus.yml

### Grafana (`polyarb-grafana`)
- **Port**: 3000
- **Purpose**: Metrics visualization and dashboards
- **Authentication**: Admin user/password
- **Provisioning**: Auto-load dashboards

## Security Features

### Container Security
- **Non-root user**: `polyarb` user with limited privileges
- **Capability dropping**: All capabilities dropped except essential ones
- **No new privileges**: Prevents privilege escalation
- **Read-only mounts**: Configuration files mounted read-only

### Network Security
- **Isolated network**: Custom bridge network (172.20.0.0/16)
- **Port exposure**: Only necessary ports exposed
- **Internal communication**: Services communicate via internal network

### Data Protection
- **Volume encryption**: Use encrypted volumes for sensitive data
- **Environment variables**: Store secrets in environment, not in images
- **Log rotation**: Configure log rotation to prevent disk exhaustion

## Monitoring and Observability

### Health Checks
All services include health checks:
```bash
# Check all service health
docker-compose ps

# Individual service health
docker inspect polyarb-engine | grep Health -A 10
```

### Metrics Collection
- **Engine metrics**: Performance, risk, execution statistics
- **System metrics**: CPU, memory, disk, network
- **Custom metrics**: Strategy performance, error rates

### Log Management
```bash
# View engine logs
docker-compose logs -f polyarb-engine

# View all logs
docker-compose logs -f

# Filter logs
docker-compose logs polyarb-engine | grep ERROR
```

### Alerting
Configure Prometheus alerting rules in `prometheus.yml`:
```yaml
groups:
  - name: polyarb
    rules:
      - alert: HighErrorRate
        expr: error_rate > 0.05
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "High error rate detected"
```

## Performance Optimization

### Build Optimizations
- **Native CPU targeting**: `RUSTFLAGS="-C target-cpu=native"`
- **Maximum optimization**: `opt-level=3`
- **Single codegen unit**: Better optimization

### Runtime Optimizations
- **Memory limits**: Configured per service
- **CPU limits**: Prevent resource contention
- **Connection pooling**: Database and Redis connection pools

### Caching Strategy
- **Market data**: 5-minute TTL
- **Opportunity cache**: 1-minute TTL
- **Session cache**: 30-minute TTL

## Scaling

### Horizontal Scaling
```yaml
# docker-compose.override.yml
services:
  polyarb-engine:
    deploy:
      replicas: 3
    environment:
      - ENGINE_INSTANCE_ID={{.Task.Slot}}
```

### Load Balancing
Use HAProxy or Nginx for load balancing:
```nginx
upstream polyarb {
    server polyarb-engine-1:3001;
    server polyarb-engine-2:3001;
    server polyarb-engine-3:3001;
}
```

## Backup and Recovery

### Database Backup
```bash
# PostgreSQL backup
docker-compose exec postgres pg_dump -U polyarb polyarb > backup.sql

# Redis backup
docker-compose exec redis redis-cli BGSAVE
```

### Configuration Backup
```bash
# Backup environment and configs
tar -czf backup-$(date +%Y%m%d).tar.gz .env docker-compose.yml prometheus.yml
```

### Disaster Recovery
1. Restore from backups
2. Restart services: `docker-compose up -d`
3. Verify health checks
4. Monitor logs for issues

## Troubleshooting

### Common Issues

#### Engine Won't Start
```bash
# Check logs
docker-compose logs polyarb-engine

# Verify environment
docker-compose exec polyarb-engine env | grep ENGINE

# Check permissions
docker-compose exec polyarb-engine ls -la /opt/polyarb
```

#### Database Connection Issues
```bash
# Test connectivity
docker-compose exec polyarb-engine ping postgres

# Check database logs
docker-compose logs postgres

# Verify credentials
docker-compose exec postgres psql -U polyarb -d polyarb -c "\l"
```

#### High Memory Usage
```bash
# Monitor memory usage
docker stats

# Check for memory leaks
docker-compose exec polyarb-engine ps aux

# Restart services if needed
docker-compose restart polyarb-engine
```

### Debug Mode
Enable debug logging:
```bash
# Update environment
sed -i 's/RUST_LOG=info/RUST_LOG=debug/' .env

# Restart service
docker-compose restart polyarb-engine

# View debug logs
docker-compose logs -f polyarb-engine
```

## Production Best Practices

### Security
1. **Regular updates**: Keep Docker images updated
2. **Secret management**: Use Docker secrets or external vault
3. **Network isolation**: Use private networks where possible
4. **Access control**: Implement RBAC for container access

### Performance
1. **Resource monitoring**: Set up alerts for CPU/memory usage
2. **Log rotation**: Prevent disk exhaustion
3. **Backup automation**: Schedule regular backups
4. **Health monitoring**: Monitor all service health

### Maintenance
1. **Regular updates**: Update dependencies and images
2. **Log cleanup**: Rotate and archive old logs
3. **Performance tuning**: Adjust resource limits as needed
4. **Security audits**: Regular security scans

## Support

For issues with Docker deployment:
1. Check logs: `docker-compose logs`
2. Verify configuration: `docker-compose config`
3. Test connectivity: `docker-compose exec`
4. Review resource usage: `docker stats`

## Environment Variables Reference

| Variable | Required | Default | Description |
|----------|----------|---------|-------------|
| `ENGINE_API_KEY` | Yes | - | API authentication key |
| `POLYGON_RPC_URL` | Yes | - | Polygon RPC endpoint |
| `EXECUTOR_PRIVATE_KEY` | Yes | - | Private key for transactions |
| `POLYMARKET_API_KEY` | No | - | Polymarket API key |
| `POLYMARKET_SECRET` | No | - | Polymarket API secret |
| `POLYMARKET_PASSPHRASE` | No | - | Polymarket API passphrase |
| `RUST_LOG` | No | info | Rust logging level |
| `ENGINE_PORT` | No | 3001 | Engine API port |
| `POSTGRES_DB` | No | polyarb | PostgreSQL database |
| `POSTGRES_USER` | No | polyarb | PostgreSQL user |
| `POSTGRES_PASSWORD` | No | - | PostgreSQL password |
| `GRAFANA_USER` | No | admin | Grafana admin user |
| `GRAFANA_PASSWORD` | No | - | Grafana admin password |
