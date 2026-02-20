import { NextResponse } from "next/server";

const ENGINE_URL = process.env.ENGINE_URL || "http://localhost:3001";
const API_KEY = process.env.ENGINE_API_KEY || "poly_admin_key";

export async function POST(request: Request) {
  try {
    const body = await request.json();
    const res = await fetch(`${ENGINE_URL}/toggle`, {
      method: 'POST',
      headers: { 
        'Content-Type': 'application/json',
        'x-api-key': API_KEY 
      },
      body: JSON.stringify(body)
    });
    if (!res.ok) throw new Error("Engine toggle failed");
    const data = await res.json();
    return NextResponse.json(data);
  } catch (err) {
    return NextResponse.json({ error: "Engine offline" }, { status: 503 });
  }
}
