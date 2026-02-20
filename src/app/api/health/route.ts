import { NextResponse } from "next/server";

const ENGINE_URL = process.env.ENGINE_URL || "http://localhost:3001";
const API_KEY = process.env.ENGINE_API_KEY || "poly_admin_key";

export async function GET() {
  try {
    const res = await fetch(`${ENGINE_URL}/health`, {
      headers: { 'x-api-key': API_KEY },
      cache: 'no-store'
    });
    if (!res.ok) throw new Error("Engine health check failed");
    const data = await res.json();
    return NextResponse.json(data);
  } catch (err) {
    // Return degraded health status when engine is offline
    return NextResponse.json({
      status: "degraded",
      timestamp: new Date().toISOString(),
      version: "4.0.0",
      engine: "PolyArb Engine V4",
      uptime: {
        seconds: 0,
        human_readable: "0s"
      },
      system: {
        rust_version: "1.81",
        memory_usage: "N/A",
        cpu_usage: "N/A"
      },
      components: {
        market_manager: "offline",
        executor: "offline",
        risk_engine: "offline",
        mempool_monitor: "offline",
        latency_optimizer: "offline",
        monitoring_system: "offline"
      },
      error: "Engine offline"
    });
  }
}
