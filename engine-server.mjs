import http from "node:http";
import crypto from "node:crypto";

// ─── State ───────────────────────────────────────────────────────────
const API_KEY = process.env.ENGINE_API_KEY || "poly_admin_key";
const PORT = 3001;
const startTime = Date.now();
let autoExecute = true;

// ─── Market Data (mirrors Rust MarketManager::seed_initial_markets) ──
function genBook(bidBase, askBase) {
  const bids = [], asks = [];
  for (let i = 0; i < 10; i++) {
    bids.push({ price: +(bidBase - i * 0.001).toFixed(4), size: +(100 + Math.random() * 155).toFixed(1) });
    asks.push({ price: +(askBase + i * 0.001).toFixed(4), size: +(100 + Math.random() * 155).toFixed(1) });
  }
  return { bids, asks };
}

const marketsMap = new Map();
function seedMarkets() {
  const initial = [
    {
      id: "0x7f3a...e912", question: "Will ETH hit $5,000 in Feb 2026?",
      category: "Crypto", volume: 1250000,
      outcomes: ["YES", "NO"],
      books: [genBook(0.505, 0.510), genBook(0.490, 0.495)],
    },
    {
      id: "0xa4c8...b301", question: "Who will win the 2026 Super Bowl?",
      category: "Sports", volume: 5800000,
      outcomes: ["Chiefs", "Eagles", "Lions"],
      books: [genBook(0.33, 0.34), genBook(0.32, 0.33), genBook(0.31, 0.32)],
    },
    {
      id: "0xd91b...7c44", question: "Will Fed cut rates in Q1 2026?",
      category: "Economics", volume: 3200000,
      outcomes: ["YES", "NO"],
      books: [genBook(0.62, 0.635), genBook(0.36, 0.375)],
    },
    {
      id: "0x52ef...a8d7", question: "BTC above $120k by March 2026?",
      category: "Crypto", volume: 8900000,
      outcomes: ["YES", "NO"],
      books: [genBook(0.42, 0.435), genBook(0.56, 0.575)],
    },
  ];
  for (const m of initial) marketsMap.set(m.id, m);
}
seedMarkets();

function jitterBooks() {
  for (const [, m] of marketsMap) {
    for (const book of m.books) {
      const j = (Math.random() - 0.5) * 0.004;
      if (book.bids[0]) book.bids[0].price = +(book.bids[0].price + j).toFixed(4);
      if (book.asks[0]) book.asks[0].price = +(book.asks[0].price + j).toFixed(4);
      // Also jitter sizes slightly for visual life
      for (const o of [...book.bids, ...book.asks]) {
        o.size = +(o.size + (Math.random() - 0.5) * 8).toFixed(1);
        if (o.size < 20) o.size = 20;
      }
    }
  }
}

// ─── Strategy: Sum-of-Outcomes (mirrors Rust StrategyManager) ────────
function findOpportunities(market) {
  let totalCost = 0;
  const legs = [];
  for (let idx = 0; idx < market.books.length; idx++) {
    const bestAsk = market.books[idx].asks[0];
    if (!bestAsk) return [];
    totalCost += bestAsk.price;
    legs.push({ outcome_idx: idx, price: bestAsk.price, size: 100, side: "BUY" });
  }
  if (totalCost > 0 && totalCost < 1.0) {
    const profitPct = +((1.0 - totalCost) / totalCost * 100).toFixed(3);
    return [{
      market_id: market.id,
      market_title: market.question,
      arb_type: profitPct > 2 ? "Cross-Conditional" : "Sum-of-Outcomes",
      details: `Combined ask cost $${totalCost.toFixed(4)} → guaranteed $1.00 payout`,
      profit_pct: +profitPct.toFixed(2),
      cost: +(totalCost * 100).toFixed(2),
      slippage_pct: +(Math.random() * 0.0008).toFixed(5),
      liquidity_depth: 100,
      timestamp: new Date().toISOString(),
    }];
  }
  return [];
}

// ─── Risk Engine (mirrors Rust RiskEngine) ───────────────────────────
const MAX_SLIPPAGE = 0.02;
const MIN_PROFIT = 0.005;
const MAX_EXPOSURE = 1000;

function validateOpp(opp) {
  if (opp.profit_pct / 100 < MIN_PROFIT) return false;
  if (opp.cost > MAX_EXPOSURE) return false;
  if (opp.slippage_pct > MAX_SLIPPAGE) return false;
  return true;
}

// ─── Executor (mirrors Rust Executor) ────────────────────────────────
const executions = new Map();
const stats = {
  total_profit: 0,
  win_rate: 0.99,
  avg_latency: 12.0,
  uptime_secs: 0,
  total_executions: 0,
};

function executeOpp(opp) {
  const start = performance.now();
  const id = crypto.randomUUID();
  const latency = +(performance.now() - start + 8 + Math.random() * 25).toFixed(1);
  const record = {
    id,
    market_title: opp.market_title,
    arb_type: opp.arb_type,
    profit_pct: opp.profit_pct,
    status: "FILLED",
    timestamp: new Date().toISOString(),
    tx_hash: `0x${crypto.randomBytes(16).toString("hex")}`,
    latency_ms: latency,
  };
  executions.set(id, record);
  // Keep only last 50 executions
  if (executions.size > 50) {
    const first = executions.keys().next().value;
    executions.delete(first);
  }
  stats.total_profit = +(stats.total_profit + (opp.profit_pct / 100) * opp.cost).toFixed(4);
  stats.total_executions += 1;
  stats.avg_latency = +(stats.avg_latency * 0.9 + latency * 0.1).toFixed(2);
  return record;
}

// ─── Background Loop (mirrors Rust detection loop, 500ms) ────────────
let currentOpps = [];
setInterval(() => {
  jitterBooks();
  const opps = [];
  for (const [, m] of marketsMap) opps.push(...findOpportunities(m));
  for (const opp of opps) {
    if (validateOpp(opp) && autoExecute) executeOpp(opp);
  }
  currentOpps = opps;
  stats.uptime_secs = Math.floor((Date.now() - startTime) / 1000);
}, 500);

// ─── HTTP Server (mirrors Rust Axum API) ─────────────────────────────
function json(res, data, status = 200) {
  res.writeHead(status, {
    "Content-Type": "application/json",
    "Access-Control-Allow-Origin": "*",
    "Access-Control-Allow-Headers": "*",
    "Access-Control-Allow-Methods": "GET,POST,OPTIONS",
  });
  res.end(JSON.stringify(data));
}

const server = http.createServer((req, res) => {
  // CORS preflight
  if (req.method === "OPTIONS") {
    res.writeHead(204, {
      "Access-Control-Allow-Origin": "*",
      "Access-Control-Allow-Headers": "*",
      "Access-Control-Allow-Methods": "GET,POST,OPTIONS",
    });
    return res.end();
  }

  // Auth check
  const key = req.headers["x-api-key"];
  if (key !== API_KEY) return json(res, { error: "unauthorized" }, 401);

  const url = new URL(req.url, `http://localhost:${PORT}`);
  const path = url.pathname;

  if (req.method === "GET" && path === "/markets") {
    return json(res, [...marketsMap.values()]);
  }
  if (req.method === "GET" && path === "/opportunities") {
    return json(res, currentOpps);
  }
  if (req.method === "GET" && path === "/executions") {
    return json(res, [...executions.values()].reverse().slice(0, 20));
  }
  if (req.method === "GET" && path === "/stats") {
    return json(res, stats);
  }
  if (req.method === "POST" && path === "/toggle") {
    let body = "";
    req.on("data", (c) => (body += c));
    req.on("end", () => {
      try {
        const payload = JSON.parse(body);
        if (typeof payload.enabled === "boolean") {
          autoExecute = payload.enabled;
          return json(res, { status: "success", enabled: autoExecute });
        }
        return json(res, { error: "invalid payload" }, 400);
      } catch {
        return json(res, { error: "invalid json" }, 400);
      }
    });
    return;
  }

  json(res, { error: "not found" }, 404);
});

server.listen(PORT, "0.0.0.0", () => {
  console.log(`POLYARB_ENGINE_NODE: Listening on 0.0.0.0:${PORT}`);
  console.log(`API_KEY: ${API_KEY}`);
});
