import { NextResponse } from "next/server";

const ENGINE_URL = process.env.ENGINE_URL || "http://localhost:3001";
const API_KEY = process.env.ENGINE_API_KEY || "poly_admin_key";

export async function GET() {
  try {
    const res = await fetch(`${ENGINE_URL}/markets`, {
      headers: { 'x-api-key': API_KEY },
      cache: 'no-store'
    });
    if (!res.ok) throw new Error("Engine markets unreachable");
    const data = await res.json();
    return NextResponse.json(data);
  } catch (err) {
    // Fallback for UI if engine is booting
    return NextResponse.json([
      {
        id: "21345",
        question: "Will BTC be above $100k on March 30?",
        category: "Crypto",
        volume: 1250000,
        outcomes: ["Yes", "No"],
        books: [
          { bids: [{ price: 0.98, size: 100 }], asks: [{ price: 0.99, size: 100 }] },
          { bids: [{ price: 0.01, size: 100 }], asks: [{ price: 0.02, size: 100 }] }
        ]
      }
    ]);
  }
}
