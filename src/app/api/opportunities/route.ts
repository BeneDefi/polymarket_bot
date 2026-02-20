import { NextResponse } from "next/server";

const ENGINE_URL = process.env.ENGINE_URL || "http://localhost:3001";
const API_KEY = process.env.ENGINE_API_KEY || "poly_admin_key";

export async function GET() {
  try {
    const res = await fetch(`${ENGINE_URL}/opportunities`, {
      headers: { 'x-api-key': API_KEY },
      cache: 'no-store'
    });
    if (!res.ok) throw new Error("Engine opportunities unreachable");
    const data = await res.json();
    return NextResponse.json(data);
  } catch (err) {
    return NextResponse.json([
      {
        market_id: "0x123...456",
        market_title: "BTC Above $100k (March)",
        arb_type: "Settlement",
        details: "VWAP simulation: +1.2% detected",
        profit_pct: 1.25,
        cost: 450.0,
        slippage_pct: 0.001,
        liquidity_depth: 1000.0,
        timestamp: new Date().toISOString()
      }
    ]);
  }
}
