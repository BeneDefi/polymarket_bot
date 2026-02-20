"use client";

import { useEffect, useRef, useState } from "react";

interface WebSocketMessage {
  type: string;
  data: any;
  timestamp: string;
}

interface UseWebSocketReturn {
  isConnected: boolean;
  lastMessage: WebSocketMessage | null;
  error: string | null;
  sendMessage: (message: any) => void;
  connectionCount: number;
}

export function useWebSocket(url: string): UseWebSocketReturn {
  const [isConnected, setIsConnected] = useState(false);
  const [lastMessage, setLastMessage] = useState<WebSocketMessage | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [connectionCount, setConnectionCount] = useState(0);
  
  const ws = useRef<WebSocket | null>(null);
  const reconnectTimeout = useRef<NodeJS.Timeout | null>(null);
  const reconnectAttempts = useRef(0);
  const maxReconnectAttempts = 5;

  const connect = () => {
    try {
      ws.current = new WebSocket(url);
      
      ws.current.onopen = () => {
        setIsConnected(true);
        setError(null);
        reconnectAttempts.current = 0;
        setConnectionCount(prev => prev + 1);
        console.log("WebSocket connected");
      };

      ws.current.onmessage = (event) => {
        try {
          const message: WebSocketMessage = JSON.parse(event.data);
          setLastMessage(message);
        } catch (err) {
          console.error("Failed to parse WebSocket message:", err);
        }
      };

      ws.current.onclose = (event) => {
        setIsConnected(false);
        console.log("WebSocket disconnected:", event.code, event.reason);
        
        // Attempt reconnection if not intentionally closed
        if (event.code !== 1000 && reconnectAttempts.current < maxReconnectAttempts) {
          reconnectAttempts.current++;
          const delay = Math.min(1000 * Math.pow(2, reconnectAttempts.current), 30000);
          
          reconnectTimeout.current = setTimeout(() => {
            console.log(`Attempting to reconnect (${reconnectAttempts.current}/${maxReconnectAttempts})...`);
            connect();
          }, delay);
        }
      };

      ws.current.onerror = (event) => {
        setError("WebSocket connection error");
        console.error("WebSocket error:", event);
      };

    } catch (err) {
      setError("Failed to create WebSocket connection");
      console.error("WebSocket creation error:", err);
    }
  };

  const disconnect = () => {
    if (reconnectTimeout.current) {
      clearTimeout(reconnectTimeout.current);
    }
    
    if (ws.current) {
      ws.current.close(1000, "User disconnected");
      ws.current = null;
    }
    
    setIsConnected(false);
  };

  const sendMessage = (message: any) => {
    if (ws.current && ws.current.readyState === WebSocket.OPEN) {
      ws.current.send(JSON.stringify(message));
    } else {
      console.warn("WebSocket is not connected");
    }
  };

  useEffect(() => {
    connect();
    
    return () => {
      disconnect();
    };
  }, [url]);

  // Send ping every 30 seconds to keep connection alive
  useEffect(() => {
    if (!isConnected) return;

    const pingInterval = setInterval(() => {
      sendMessage({ type: "Ping" });
    }, 30000);

    return () => clearInterval(pingInterval);
  }, [isConnected]);

  return {
    isConnected,
    lastMessage,
    error,
    sendMessage,
    connectionCount,
  };
}

// Hook for subscribing to market updates
export function useMarketSubscription(marketIds: string[]) {
  const [orderBooks, setOrderBooks] = useState<Record<string, any>>({});
  const [opportunities, setOpportunities] = useState<any[]>([]);
  
  const wsUrl = process.env.NEXT_PUBLIC_ENGINE_URL 
    ? `${process.env.NEXT_PUBLIC_ENGINE_URL.replace('http', 'ws')}/ws`
    : 'ws://localhost:3001/ws';
    
  const { isConnected, lastMessage, sendMessage } = useWebSocket(wsUrl);

  useEffect(() => {
    if (isConnected && marketIds.length > 0) {
      sendMessage({
        type: "Subscribe",
        data: { markets: marketIds }
      });
    }
  }, [isConnected, marketIds]);

  useEffect(() => {
    if (!lastMessage) return;

    switch (lastMessage.type) {
      case "OrderBookUpdate":
        setOrderBooks(prev => ({
          ...prev,
          [lastMessage.data.token_id]: lastMessage.data
        }));
        break;
        
      case "OpportunityDetected":
        setOpportunities(prev => [...prev, lastMessage.data.opportunity]);
        break;
        
      case "SystemStatus":
        console.log("System status:", lastMessage.data);
        break;
        
      case "Heartbeat":
        // Connection is alive, no action needed
        break;
        
      default:
        console.log("Unknown message type:", lastMessage.type);
    }
  }, [lastMessage]);

  return {
    isConnected,
    orderBooks,
    opportunities,
    sendMessage
  };
}
