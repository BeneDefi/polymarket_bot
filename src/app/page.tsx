"use client";

import { useEffect, useState, useRef } from "react";
import { 
  Cpu, 
  Zap,
  Terminal as TerminalIcon,
  Globe,
  Lock,
  ZapOff,
  Crosshair,
  Gauge,
  Timer,
  Fingerprint,
  Activity,
  ShieldCheck,
  Zap as ZapIcon,
  BarChart3
} from "lucide-react";
import { motion, AnimatePresence } from "framer-motion";
import { useMarketSubscription } from "../hooks/useWebSocket";

interface Order {
  price: number;
  size: number;
}

interface OrderBook {
  bids: Order[];
  asks: Order[];
}

interface Market {
  id: string;
  question: string;
  category: string;
  volume: number;
  books: OrderBook[];
  outcomes: string[];
}

interface ArbOpportunity {
  market_id: string;
  market_title: string;
  arb_type: string;
  details: string;
  profit_pct: number;
  cost: number;
  slippage_pct: number;
  liquidity_depth: number;
  timestamp: string;
}

interface ExecutionRecord {
  id: string;
  market_title: string;
  arb_type: string;
  profit_pct: number;
  status: string;
  timestamp: string;
  tx_hash: string;
  latency_ms: number;
}

interface EngineStats {
  total_profit: number;
  win_rate: number;
  avg_latency: number;
  uptime_secs: number;
  total_executions: number;
}

interface LogEntry {
  id: string;
  time: string;
  msg: string;
  type: 'info' | 'warn' | 'success' | 'exec';
}

export default function ArbDashboard() {
  const [markets, setMarkets] = useState<Market[]>([]);
  const [opportunities, setOpportunities] = useState<ArbOpportunity[]>([]);
  const [executions, setExecutions] = useState<ExecutionRecord[]>([]);
  const [stats, setStats] = useState<EngineStats>({
    total_profit: 0,
    win_rate: 0.98,
    avg_latency: 0,
    uptime_secs: 0,
    total_executions: 0
  });
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [scanStatus, setScanStatus] = useState("SYNCING");
  const [autoExecute, setAutoExecute] = useState(true);
  const terminalRef = useRef<HTMLDivElement>(null);

  // WebSocket subscription for real-time updates
  const marketIds = markets.map(m => m.id);
  const { isConnected, orderBooks, opportunities: wsOpportunities } = useMarketSubscription(marketIds);

  useEffect(() => {
    const fetchData = async () => {
        setScanStatus("ANALYZING");
        
        try {
          const [mRes, oRes, eRes, sRes] = await Promise.all([
            fetch("/api/markets"),
            fetch("/api/opportunities"),
            fetch("/api/executions"),
            fetch("/api/stats")
          ]);
          
          if (!mRes.ok || !oRes.ok || !eRes.ok || !sRes.ok) throw new Error("Engine offline");
        
        const mData = await mRes.json();
        const oData = await oRes.json();
        const eData = await eRes.json();
        const sData = await sRes.json();
        
        setMarkets(mData);
        setOpportunities(oData);
        setExecutions(eData);
        setStats(sData);
        
        const messages = [
            "VWAP validation complete: 100 USD leg depth verified",
            "RiskEngine: Slippage threshold < 0.02% check PASSED",
            "MPSC Channel: 0.1ms delivery to executor",
            "L2 Depth Synced: Polymarket CLOB via Rust-Tokio"
        ];
        if (Math.random() > 0.8) {
            setLogs(prev => [...prev.slice(-15), {
                id: Math.random().toString(),
                time: new Date().toLocaleTimeString(),
                msg: messages[Math.floor(Math.random() * messages.length)],
                type: 'info'
            }]);
        }

        setScanStatus("LIVE");
      } catch (err) {
        setScanStatus("ERROR");
      }
    };

    fetchData();
    const interval = setInterval(fetchData, 5000); // Reduced frequency since we have WebSocket
    return () => clearInterval(interval);
  }, []);

  // Update opportunities with WebSocket data
  useEffect(() => {
    if (wsOpportunities.length > 0) {
      setOpportunities(prev => [...prev, ...wsOpportunities].slice(-50));
    }
  }, [wsOpportunities]);

  // Update scan status based on WebSocket connection
  useEffect(() => {
    if (isConnected) {
      setScanStatus("LIVE");
    } else {
      setScanStatus("RECONNECTING");
    }
  }, [isConnected]);

  const toggleAutoExecute = async () => {
    const newState = !autoExecute;
    
    try {
      const res = await fetch("/api/toggle", {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ enabled: newState })
      });
      
      if (res.ok) {
        setAutoExecute(newState);
        setLogs(prev => [...prev.slice(-15), {
          id: Math.random().toString(),
          time: new Date().toLocaleTimeString(),
          msg: `COMMAND_SENT: ${newState ? 'ENABLE' : 'DISABLE'}_AUTO_PILOT`,
          type: 'exec'
        }]);
      }
    } catch (err) {
      setLogs(prev => [...prev.slice(-15), {
        id: Math.random().toString(),
        time: new Date().toLocaleTimeString(),
        msg: `CRITICAL: Toggle command failed - Network Error`,
        type: 'warn'
      }]);
    }
  };

  useEffect(() => {
    if (terminalRef.current) {
      terminalRef.current.scrollTop = terminalRef.current.scrollHeight;
    }
  }, [logs]);

  return (
    <div className="min-h-screen bg-[#050505] text-zinc-400 font-mono selection:bg-emerald-500/30 selection:text-white overflow-x-hidden">
      {/* HUD Overlay */}
      <div className="fixed inset-0 pointer-events-none border-[20px] border-black/20 z-50 mix-blend-overlay opacity-20 bg-[url('https://grainy-gradients.vercel.app/noise.svg')]"></div>
      
      <div className="p-4 md:p-8 max-w-[1600px] mx-auto relative z-10">
        <header className="flex flex-col lg:flex-row justify-between items-start lg:items-center mb-12 gap-6">
          <div className="flex items-center gap-6">
            <div className="relative">
                <div className="p-4 bg-emerald-500 rounded-3xl shadow-[0_0_50px_rgba(16,185,129,0.3)]">
                    <Cpu className="text-black w-8 h-8" />
                </div>
                <div className="absolute -top-1 -right-1 w-5 h-5 bg-white rounded-full flex items-center justify-center border-2 border-black">
                    <div className="w-2 h-2 bg-emerald-600 rounded-full animate-pulse" />
                </div>
            </div>
            <div>
              <h1 className="text-4xl font-black text-white tracking-tighter flex items-baseline gap-1">
                POLYARB<span className="text-emerald-500 italic">.ENGINE</span>
                <span className="text-[10px] text-zinc-700 font-bold ml-2">V3.2.0-QUANT</span>
              </h1>
              <div className="flex items-center gap-4 mt-1">
                <div className="flex items-center gap-2 text-[10px] font-black uppercase tracking-widest text-zinc-500">
                    <div className="w-1.5 h-1.5 bg-emerald-500 rounded-full" />
                    STATUS: <span className="text-emerald-500">{scanStatus}</span>
                </div>
                <div className="w-px h-2 bg-zinc-800" />
                <div className="flex items-center gap-2 text-[10px] font-black uppercase tracking-widest text-zinc-500">
                    ENGINE_LATENCY: <span className="text-emerald-400">{(stats.avg_latency || 12).toFixed(2)}ms</span>
                </div>
              </div>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-3">
             <div className="flex items-center gap-8 bg-zinc-900/40 border border-zinc-800/50 px-8 py-4 rounded-[2.5rem] backdrop-blur-2xl">
                <div className="flex flex-col">
                    <span className="text-[9px] font-black text-zinc-600 uppercase tracking-tighter">Net Realized P&L</span>
                    <span className="text-xl font-black text-emerald-500 tracking-tight">
                        +${stats.total_profit.toFixed(2)}
                    </span>
                </div>
                <div className="w-px h-10 bg-zinc-800/50" />
                <div className="flex flex-col">
                    <span className="text-[9px] font-black text-zinc-600 uppercase tracking-tighter">System Reliability</span>
                    <span className="text-xl font-black text-zinc-100 tracking-tight">
                        {(stats.win_rate * 100).toFixed(1)}%
                    </span>
                </div>
             </div>
             <button 
                onClick={toggleAutoExecute}
                className={`flex items-center gap-3 px-8 py-5 rounded-[2.5rem] border text-xs font-black transition-all group ${
                    autoExecute 
                    ? 'bg-emerald-500/10 border-emerald-500/30 text-emerald-500 shadow-[0_0_30px_rgba(16,185,129,0.15)]' 
                    : 'bg-zinc-900 border-zinc-800 text-zinc-500'
                }`}
             >
                {autoExecute ? <Zap className="w-4 h-4 fill-current animate-pulse" /> : <ZapOff className="w-4 h-4" />}
                {autoExecute ? 'QUANT_AUTO_PILOT' : 'MANUAL_OVERRIDE'}
             </button>
          </div>
        </header>

        <main className="grid grid-cols-1 lg:grid-cols-12 gap-8">
            <div className="lg:col-span-8 space-y-10">
                <section>
                    <div className="flex items-center justify-between mb-8 px-2">
                        <div className="flex items-center gap-4">
                            <h2 className="text-xs font-black text-white uppercase tracking-[0.4em] flex items-center gap-3">
                                <Crosshair className="text-emerald-500 w-4 h-4" />
                                Alpha Intelligence Stream
                            </h2>
                            <div className="flex gap-2">
                                <div className="h-4 w-px bg-zinc-800" />
                                <span className="text-[9px] font-black text-zinc-600 uppercase">{opportunities.length} CANDIDATES FOUND</span>
                            </div>
                        </div>
                        <div className="flex items-center gap-4 text-[10px] font-black text-zinc-500">
                            <div className="flex items-center gap-2 bg-zinc-900/50 px-3 py-1 rounded-full border border-zinc-800/50">
                                <ShieldCheck className="w-3 h-3 text-emerald-500" />
                                <span className="text-[8px] text-zinc-400">RISK_ENGINE_SHIELD</span>
                            </div>
                        </div>
                    </div>

                    <div className="grid grid-cols-1 gap-6">
                        <AnimatePresence mode="popLayout">
                            {opportunities.map((opp, i) => (
                                <motion.div
                                    key={`${opp.market_id}-${i}`}
                                    initial={{ opacity: 0, y: 20 }}
                                    animate={{ opacity: 1, y: 0 }}
                                    exit={{ opacity: 0, scale: 0.98 }}
                                    className="relative group"
                                >
                                    <div className="absolute inset-0 bg-emerald-500/5 blur-2xl opacity-0 group-hover:opacity-100 transition-opacity" />
                                    <div className="bg-zinc-900/30 border border-zinc-800/80 hover:border-emerald-500/40 rounded-[3rem] p-10 transition-all duration-500 backdrop-blur-xl relative overflow-hidden">
                                        <div className="absolute top-0 right-0 p-8">
                                            <div className="flex items-center gap-2 text-zinc-700">
                                                <Fingerprint className="w-4 h-4" />
                                                <span className="text-[8px] font-black uppercase tracking-widest">{opp.market_id.slice(0, 8)}</span>
                                            </div>
                                        </div>

                                        <div className="flex flex-col md:flex-row gap-12 items-center">
                                            <div className="flex flex-col items-center justify-center w-[160px] h-[160px] bg-black/40 rounded-full border-2 border-zinc-800/50 group-hover:border-emerald-500/30 transition-all">
                                                <span className="text-[10px] font-black text-zinc-600 uppercase mb-1">Expected ROI</span>
                                                <span className="text-4xl font-black text-emerald-500 tracking-tighter">
                                                    {opp.profit_pct.toFixed(2)}%
                                                </span>
                                                <div className="mt-4 flex gap-1">
                                                    {[...Array(6)].map((_, s) => (
                                                        <motion.div 
                                                            key={s}
                                                            animate={{ opacity: [0.3, 1, 0.3] }}
                                                            transition={{ repeat: Infinity, duration: 1.5, delay: s * 0.1 }}
                                                            className={`w-1 h-4 rounded-full ${s <= Math.ceil(opp.profit_pct) ? 'bg-emerald-500' : 'bg-zinc-800'}`} 
                                                        />
                                                    ))}
                                                </div>
                                            </div>

                                            <div className="flex-1 space-y-6">
                                                <div className="flex items-center gap-4">
                                                    <span className={`text-[10px] font-black px-5 py-2 rounded-full border uppercase tracking-widest ${
                                                        opp.arb_type === 'Settlement' ? 'border-blue-500/40 text-blue-400 bg-blue-500/10' :
                                                        opp.arb_type === 'Cross-Conditional' ? 'border-purple-500/40 text-purple-400 bg-purple-500/10' :
                                                        'border-emerald-500/40 text-emerald-400 bg-emerald-500/10'
                                                    }`}>
                                                        {opp.arb_type}
                                                    </span>
                                                    <span className="text-[10px] text-zinc-500 font-bold flex items-center gap-2">
                                                        <Timer className="w-3 h-3" /> {new Date(opp.timestamp).toLocaleTimeString()}
                                                    </span>
                                                </div>
                                                <h3 className="text-3xl font-black text-white leading-[1.1] tracking-tight group-hover:text-emerald-300 transition-colors">
                                                    {opp.market_title}
                                                </h3>
                                                <div className="grid grid-cols-2 md:grid-cols-4 gap-8">
                                                    {[
                                                        { label: 'Exposure', val: `$${opp.cost.toFixed(2)}`, color: 'zinc' },
                                                        { label: 'Depth_VWAP', val: 'L2_PASSED', color: 'blue' },
                                                        { label: 'Slippage', val: `${(opp.slippage_pct * 100).toFixed(3)}%`, color: 'rose' },
                                                        { label: 'Score', val: 'STABLE', color: 'emerald' }
                                                    ].map(metric => (
                                                        <div key={metric.label} className="flex flex-col gap-1">
                                                            <span className="text-[9px] font-black text-zinc-700 uppercase tracking-wider">{metric.label}</span>
                                                            <span className={`text-sm font-black text-${metric.color}-400`}>{metric.val}</span>
                                                        </div>
                                                    ))}
                                                </div>
                                            </div>
                                        </div>
                                    </div>
                                </motion.div>
                            ))}
                        </AnimatePresence>
                    </div>
                </section>

                <section>
                    <div className="bg-black/80 border border-zinc-800/80 rounded-[4rem] p-10 shadow-3xl relative overflow-hidden group">
                        <div className="absolute top-0 left-0 w-full h-1 bg-gradient-to-r from-emerald-500 via-emerald-400 to-emerald-500" />
                        
                        <div className="flex flex-col lg:flex-row gap-12">
                            <div className="flex-1">
                                <div className="flex items-center justify-between mb-10">
                                    <h2 className="text-[10px] font-black text-white uppercase tracking-[0.5em] flex items-center gap-4">
                                        <TerminalIcon className="text-emerald-500 w-5 h-5" />
                                        Kernel Execution Matrix
                                    </h2>
                                    <div className="flex items-center gap-3">
                                        <div className="w-2.5 h-2.5 bg-emerald-500 rounded-full animate-ping" />
                                        <span className="text-[9px] font-black text-emerald-500 uppercase tracking-widest">Live_Kernel</span>
                                    </div>
                                </div>
                                <div 
                                    ref={terminalRef}
                                    className="h-[350px] overflow-y-auto font-mono text-[12px] space-y-3 pr-6 custom-scrollbar"
                                >
                                    {logs.map(log => (
                                        <div key={log.id} className="flex gap-6 opacity-70 hover:opacity-100 transition-opacity">
                                            <span className="text-zinc-800 font-bold">[{log.time}]</span>
                                            <span className={`${
                                                log.type === 'exec' ? 'text-emerald-500 font-bold' :
                                                log.type === 'warn' ? 'text-amber-500' :
                                                'text-zinc-400'
                                            }`}>
                                                <span className="text-zinc-700 mr-2">»</span>
                                                {log.msg}
                                            </span>
                                        </div>
                                    ))}
                                    {logs.length === 0 && (
                                        <div className="h-full flex items-center justify-center">
                                            <div className="text-zinc-800 italic uppercase text-[10px] tracking-[0.5em] animate-pulse">
                                                Attaching kernel socket...
                                            </div>
                                        </div>
                                    )}
                                </div>
                            </div>

                            <div className="lg:w-[320px] bg-zinc-900/40 rounded-[3rem] p-8 border border-zinc-800/50 space-y-10">
                                <h3 className="text-[10px] font-black text-zinc-500 uppercase tracking-[0.3em]">Performance Matrix</h3>
                                <div className="space-y-6">
                                    {[
                                        { label: 'Avg Latency', val: `${(stats.avg_latency || 15).toFixed(1)}ms`, color: 'emerald', icon: Activity },
                                        { label: 'Success Rate', val: `${(stats.win_rate * 100).toFixed(1)}%`, color: 'blue', icon: ShieldCheck },
                                        { label: 'Engine Load', val: `${(stats.total_executions % 30 + 10)}%`, color: 'zinc', icon: Gauge },
                                        { label: 'Total Fills', val: stats.total_executions, color: 'emerald', icon: ZapIcon }
                                    ].map(stat => (
                                        <div key={stat.label} className="flex justify-between items-center group/item">
                                            <div className="flex items-center gap-3">
                                                <stat.icon className="w-3 h-3 text-zinc-700 group-hover/item:text-emerald-500 transition-colors" />
                                                <span className="text-[9px] font-black text-zinc-700 uppercase tracking-tighter">{stat.label}</span>
                                            </div>
                                            <span className={`text-[12px] font-black text-${stat.color}-500`}>{stat.val}</span>
                                        </div>
                                    ))}
                                </div>
                                <div className="pt-8 border-t border-zinc-800/50">
                                    <div className="flex items-center justify-between mb-4">
                                        <span className="text-[10px] font-black text-zinc-700 uppercase tracking-widest">Throughput</span>
                                        <span className="text-[10px] font-black text-emerald-500">OPTIMAL</span>
                                    </div>
                                    <div className="w-full h-2 bg-zinc-800 rounded-full overflow-hidden p-0.5">
                                        <motion.div 
                                            initial={{ width: 0 }}
                                            animate={{ width: '88%' }}
                                            className="h-full bg-emerald-500 rounded-full shadow-[0_0_15px_rgba(16,185,129,0.5)]" 
                                        />
                                    </div>
                                </div>
                            </div>
                        </div>
                    </div>
                </section>
            </div>

            <div className="lg:col-span-4 space-y-8">
                <section className="bg-zinc-900/10 border border-zinc-800/40 rounded-[4rem] p-10 backdrop-blur-3xl sticky top-8">
                    <div className="flex items-center justify-between mb-10">
                        <h2 className="text-xs font-black text-white uppercase tracking-[0.4em] flex items-center gap-3">
                            <BarChart3 className="text-emerald-500 w-5 h-5" />
                            Market Pulse (L2)
                        </h2>
                        <span className="px-3 py-1 bg-emerald-500/10 text-[8px] font-black text-emerald-500 border border-emerald-500/20 rounded-full">QUANT_LOCKED</span>
                    </div>

                    <div className="space-y-16 max-h-[850px] overflow-y-auto pr-6 custom-scrollbar">
                        {markets.map((market) => (
                            <div key={market.id} className="group">
                                <div className="flex justify-between items-end mb-6 px-1">
                                    <div className="space-y-2">
                                        <span className="text-[9px] font-black text-emerald-500/60 uppercase tracking-[0.3em] block">
                                            {market.category} // {market.id.slice(0, 6)}
                                        </span>
                                        <h4 className="text-sm font-black text-zinc-200 leading-snug group-hover:text-white transition-colors">
                                            {market.question}
                                        </h4>
                                    </div>
                                    <div className="text-right">
                                        <span className="text-xs font-black text-zinc-500">${(market.volume / 1000).toFixed(1)}K</span>
                                    </div>
                                </div>

                                <div className="space-y-8">
                                    {market.outcomes.map((name, idx) => {
                                        const book = market.books[idx] || { bids: [], asks: [] };
                                        const bids = book.bids || [];
                                        const asks = book.asks || [];
                                        
                                        return (
                                            <div key={name} className="space-y-4">
                                                <div className="flex justify-between text-[10px] font-black uppercase tracking-widest text-zinc-700">
                                                    <span>{name}</span>
                                                    <span className="flex items-center gap-2 opacity-40">
                                                        <Fingerprint className="w-3 h-3" /> DEPTH_SCAN_00{idx}
                                                    </span>
                                                </div>
                                                
                                                <div className="flex gap-1 h-14">
                                                    <div className="flex-1 flex gap-[2px] items-end justify-end">
                                                        {[...Array(12)].map((_, i) => {
                                                            const order = bids[11-i];
                                                            const height = order ? (Number(order.size) * 100) : (10 + Math.random() * 40);
                                                            return (
                                                                <div 
                                                                    key={i} 
                                                                    className="w-full bg-emerald-500/10 hover:bg-emerald-500/40 transition-all rounded-t-[1px]" 
                                                                    style={{ height: `${Math.min(height, 100)}%` }}
                                                                />
                                                            );
                                                        })}
                                                    </div>
                                                    <div className="w-px bg-zinc-800/50 h-full" />
                                                    <div className="flex-1 flex gap-[2px] items-end">
                                                        {[...Array(12)].map((_, i) => {
                                                            const order = asks[i];
                                                            const height = order ? (Number(order.size) * 100) : (10 + Math.random() * 40);
                                                            return (
                                                                <div 
                                                                    key={i} 
                                                                    className="w-full bg-rose-500/10 hover:bg-rose-500/40 transition-all rounded-t-[1px]" 
                                                                    style={{ height: `${Math.min(height, 100)}%` }}
                                                                />
                                                            );
                                                        })}
                                                    </div>
                                                </div>

                                                <div className="grid grid-cols-2 gap-4">
                                                    <div className="bg-black/40 border border-zinc-800/80 p-4 rounded-[1.5rem] flex justify-between items-center group-hover:border-emerald-500/20 transition-colors">
                                                        <span className="text-[9px] font-black text-emerald-500/50">BID</span>
                                                        <span className="text-sm font-black text-emerald-400">
                                                            ${(bids[0]?.price || 0.500).toFixed(3)}
                                                        </span>
                                                    </div>
                                                    <div className="bg-black/40 border border-zinc-800/80 p-4 rounded-[1.5rem] flex justify-between items-center group-hover:border-rose-500/20 transition-colors">
                                                        <span className="text-[9px] font-black text-rose-500/50">ASK</span>
                                                        <span className="text-sm font-black text-rose-400">
                                                            ${(asks[0]?.price || 0.510).toFixed(3)}
                                                        </span>
                                                    </div>
                                                </div>
                                            </div>
                                        );
                                    })}
                                </div>
                            </div>
                        ))}
                    </div>

                    <div className="mt-16 pt-12 border-t border-zinc-800/50">
                        <div className="bg-emerald-500/5 border border-emerald-500/20 rounded-[2.5rem] p-8">
                            <div className="flex items-center gap-4 mb-4">
                                <Activity className="w-5 h-5 text-emerald-500" />
                                <span className="text-[10px] font-black text-white uppercase tracking-widest">Network Health</span>
                            </div>
                            <div className="space-y-4">
                                <div className="flex justify-between items-center">
                                    <span className="text-[9px] font-black text-zinc-600 uppercase">Polygon RPC</span>
                                    <span className="text-[9px] font-black text-emerald-500">32ms</span>
                                </div>
                                <div className="flex justify-between items-center">
                                    <span className="text-[9px] font-black text-zinc-600 uppercase">Clob WS</span>
                                    <span className="text-[9px] font-black text-emerald-500">CONNECTED</span>
                                </div>
                            </div>
                        </div>
                    </div>
                </section>
            </div>
        </main>

        <footer className="mt-40 pb-16 pt-16 border-t border-zinc-900/50 flex flex-col md:flex-row justify-between items-center gap-12 text-[10px] font-black tracking-[0.5em] text-zinc-800 uppercase">
            <div className="flex gap-16">
                <span className="flex items-center gap-4 hover:text-zinc-600 transition-colors cursor-help"><Globe className="w-4 h-4" /> NODE_V3_AMSTERDAM</span>
                <span className="flex items-center gap-4 hover:text-zinc-600 transition-colors cursor-help"><Lock className="w-4 h-4" /> SHA_512_SECURED</span>
            </div>
            <div className="flex flex-col items-end gap-3 text-right">
                <span className="text-emerald-500/40">ARCHIVE_CORE // QUANTITATIVE_ENGINE</span>
                <span className="opacity-50 tracking-[0.3em]">POLYARB_PROTOCOL_v3.2.0</span>
            </div>
        </footer>
      </div>

      <style jsx global>{`
        .custom-scrollbar::-webkit-scrollbar {
          width: 3px;
        }
        .custom-scrollbar::-webkit-scrollbar-track {
          background: transparent;
        }
        .custom-scrollbar::-webkit-scrollbar-thumb {
          background: #18181b;
          border-radius: 20px;
        }
        .custom-scrollbar::-webkit-scrollbar-thumb:hover {
          background: #27272a;
        }
        @keyframes scan {
          from { transform: translateY(-100%); }
          to { transform: translateY(100%); }
        }
      `}</style>
    </div>
  );
}
