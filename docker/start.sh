#!/bin/sh

# Start script for PolyArb Frontend + Backend
set -e

echo "🚀 Starting PolyArb Engine..."

# Start backend in background
echo "📡 Starting backend engine on port $ENGINE_PORT..."
./backend/engine &

# Wait for backend to be ready
echo "⏳ Waiting for backend to be ready..."
while ! curl -f http://localhost:$ENGINE_PORT/health >/dev/null 2>&1; do
    sleep 1
done

echo "✅ Backend is ready!"

# Start frontend
echo "🌐 Starting frontend on port $PORT..."
exec node server.js
