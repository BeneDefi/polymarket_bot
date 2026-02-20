# PolyArb Docker Setup

This document explains how to deploy PolyArb using Docker and Docker Compose.

## Quick Start

### 1. Environment Setup

Copy the environment file and configure your settings:

```bash
cp .env.example .env
```

Edit `.env` with your configuration:

```env
# API Keys
ENGINE_API_KEY=your_secure_api_key
POLYGON_RPC_URL=https://polygon-rpc.com
POLYMARKET_API_KEY=your_polymarket_api_key
POLYMARKET_SECRET=your_polymarket_secret
POLYMARKET_PASSPHRASE=your_polymarket_passphrase
EXECUTOR_PRIVATE_KEY=your_private_key

# Database (optional)
POSTGRES_DB=polyarb
POSTGRES_USER=polyarb
POSTGRES_PASSWORD=your_postgres_password

# Grafana (optional)
GRAFANA_USER=admin
GRAFANA_PASSWORD=your_grafana_password
```

### 2. Basic Deployment

Run the main application (frontend + backend):

```bash
docker-compose up -d
```

This will start:
- Frontend on `http://localhost:3000`
- Backend API on `http://localhost:3001`

### 3. With Monitoring Stack

Enable Redis, PostgreSQL, Prometheus, and Grafana:

```bash
docker-compose --profile monitoring up -d
docker-compose --profile database up -d
```

This will start additional services:
- Redis on `http://localhost:6379`
- PostgreSQL on `http://localhost:5432`
- Prometheus on `http://localhost:9090`
- Grafana on `http://localhost:3002`

## Services

### Main Application

- **Container**: `polyarb-app`
- **Ports**: 
  - `3000` (Frontend)
  - `3001` (Backend API)
- **Health Check**: `http://localhost:3000/health`

### Optional Services

#### Redis (Caching)
- **Container**: `polyarb-redis`
- **Port**: `6379`
- **Profile**: `monitoring`

#### PostgreSQL (Audit Logs)
- **Container**: `polyarb-postgres`
- **Port**: `5432`
- **Profile**: `database`
- **Database**: `polyarb`
- **User**: `polyarb`

#### Prometheus (Metrics)
- **Container**: `polyarb-prometheus`
- **Port**: `9090`
- **Profile**: `monitoring`
- **Web UI**: `http://localhost:9090`

#### Grafana (Visualization)
- **Container**: `polyarb-grafana`
- **Port**: `3002` (mapped to container port 3000)
- **Profile**: `monitoring`
- **Web UI**: `http://localhost:3002`
- **Default Login**: `admin` / password from `.env`

## Development

### Build Only

```bash
docker build -t polyarb .
```

### Run with Custom Environment

```bash
docker run -p 3000:3000 -p 3001:3001 \
  -e ENGINE_API_KEY=your_key \
  -e POLYGON_RPC_URL=your_url \
  polyarb
```

### Development Mode

For development, you can mount source code:

```bash
docker-compose -f docker-compose.yml -f docker-compose.dev.yml up
```

## Production Considerations

### Security

- Non-root user (`polyarb`) with UID 1001
- Dropped capabilities
- No new privileges
- Read-only environment file mounting

### Performance

- Multi-stage builds for smaller images
- Rust compiled with native optimizations
- Alpine Linux for smaller footprint
- Resource limits configured

### Monitoring

- Health checks for all services
- Prometheus metrics collection
- Grafana dashboards for visualization
- Log aggregation ready

### Persistence

- Named volumes for data persistence
- Logs mounted to host filesystem
- Database data persisted
- Redis data persisted

## Troubleshooting

### Health Check Failures

Check logs:
```bash
docker-compose logs polyarb-app
```

Verify backend is responding:
```bash
curl http://localhost:3001/health
```

### Database Connection Issues

Check PostgreSQL logs:
```bash
docker-compose logs polyarb-postgres
```

Test database connection:
```bash
docker exec -it polyarb-postgres psql -U polyarb -d polyarb
```

### Performance Issues

Monitor resource usage:
```bash
docker stats
```

Check logs for errors:
```bash
docker-compose logs -f polyarb-app
```

## Scaling

### Horizontal Scaling

For multiple instances:

```yaml
services:
  polyarb:
    deploy:
      replicas: 3
    # ... rest of config
```

### Load Balancing

Add a load balancer (nginx/traefik) in front of multiple instances.

## Backup and Recovery

### Database Backup

```bash
docker exec polyarb-postgres pg_dump -U polyarb polyarb > backup.sql
```

### Volume Backup

```bash
docker run --rm -v polyarb_postgres-data:/data -v $(pwd):/backup \
  alpine tar czf /backup/postgres-backup.tar.gz -C /data .
```

## Updates

### Update Application

```bash
docker-compose pull
docker-compose up -d
```

### Update with Zero Downtime

```bash
docker-compose up -d --no-deps polyarb
```

## Support

For issues:

1. Check logs: `docker-compose logs [service]`
2. Verify environment variables
3. Check resource usage
4. Review health check status
5. Consult the main README.md
