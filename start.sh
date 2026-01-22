#!/bin/bash
#
# Engram Startup Script
# 
# ARCHITECTURE:
# ┌────────────────────────────────────────────┐
# │          USER'S LLM APPLICATION            │
# └────────────────────┬───────────────────────┘
#                      │ HTTP
#                      ▼
# ┌────────────────────────────────────────────┐
# │         ENGRAM API (Rust/Axum)             │
# │              Port 8080                     │
# │   /internal/* - Dashboard (Supabase JWT)   │
# │   /v1/* - Product API (X-API-Key)          │
# └────────────────────┬───────────────────────┘
#                      │ HTTP
#                      ▼
# ┌────────────────────────────────────────────┐
# │         ML SERVICE (Python/FastAPI)        │
# │              Port 8081                     │
# │   GLiNER + spaCy + Nomic embeddings        │
# └────────────────────────────────────────────┘
#
# Usage:
#   ./start.sh          # Start both services
#   ./start.sh --stop   # Stop all services

set -e
cd "$(dirname "$0")"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

# PID files
ML_PID_FILE=".ml.pid"
API_PID_FILE=".api.pid"

stop_services() {
    echo -e "${YELLOW}Stopping Engram services...${NC}"
    
    if [ -f "$ML_PID_FILE" ]; then
        pid=$(cat "$ML_PID_FILE")
        if kill -0 "$pid" 2>/dev/null; then
            kill "$pid" 2>/dev/null || true
            echo -e "${GREEN}Stopped ML service (PID $pid)${NC}"
        fi
        rm -f "$ML_PID_FILE"
    fi
    
    if [ -f "$API_PID_FILE" ]; then
        pid=$(cat "$API_PID_FILE")
        if kill -0 "$pid" 2>/dev/null; then
            kill "$pid" 2>/dev/null || true
            echo -e "${GREEN}Stopped API server (PID $pid)${NC}"
        fi
        rm -f "$API_PID_FILE"
    fi
    
    # Also kill by port just in case
    lsof -ti:8080 2>/dev/null | xargs kill 2>/dev/null || true
    lsof -ti:8081 2>/dev/null | xargs kill 2>/dev/null || true
    
    echo -e "${GREEN}All services stopped${NC}"
}

start_ml() {
    echo -e "${YELLOW}Starting ML service on port 8081...${NC}"
    
    # Check if already running
    if [ -f "$ML_PID_FILE" ] && kill -0 $(cat "$ML_PID_FILE") 2>/dev/null; then
        echo -e "${GREEN}ML service already running (PID $(cat $ML_PID_FILE))${NC}"
        return
    fi
    
    # Start Python ML service
    python3 ml.py > logs/ml.log 2>&1 &
    echo $! > "$ML_PID_FILE"
    
    echo -e "${GREEN}ML service started (PID $(cat $ML_PID_FILE))${NC}"
    
    # Wait for ML service to be ready
    echo -e "${YELLOW}Waiting for ML service to load models...${NC}"
    for i in {1..90}; do
        if curl -s http://127.0.0.1:8081/health > /dev/null 2>&1; then
            echo -e "${GREEN}ML service ready!${NC}"
            return
        fi
        sleep 1
    done
    
    echo -e "${RED}ML service did not start in time. Check logs/ml.log${NC}"
}

start_api() {
    echo -e "${YELLOW}Starting API server on port 8080...${NC}"
    
    # Check if already running
    if [ -f "$API_PID_FILE" ] && kill -0 $(cat "$API_PID_FILE") 2>/dev/null; then
        echo -e "${GREEN}API server already running (PID $(cat $API_PID_FILE))${NC}"
        return
    fi
    
    # Build and run Rust API
    cargo build -p engram-api --release 2>&1 | tail -3
    
    ./target/release/engram-api > logs/api.log 2>&1 &
    echo $! > "$API_PID_FILE"
    
    echo -e "${GREEN}API server started (PID $(cat $API_PID_FILE))${NC}"
    
    # Wait for API to be ready
    sleep 1
    if curl -s http://127.0.0.1:8080/health > /dev/null 2>&1; then
        echo -e "${GREEN}API server ready!${NC}"
    fi
}

# Create logs directory
mkdir -p logs

# Parse arguments
case "$1" in
    --stop)
        stop_services
        ;;
    *)
        # Check for .env
        if [ ! -f "api/.env" ]; then
            echo -e "${RED}Missing api/.env file!${NC}"
            echo "Create it with:"
            echo "  UPSTASH_REDIS_URL=..."
            echo "  UPSTASH_REDIS_TOKEN=..."
            echo "  SUPABASE_URL=..."
            echo "  SUPABASE_ANON_KEY=..."
            echo "  SUPABASE_SERVICE_KEY=..."
            exit 1
        fi
        
        echo -e "${GREEN}╔════════════════════════════════════════╗${NC}"
        echo -e "${GREEN}║        ENGRAM STARTUP                  ║${NC}"
        echo -e "${GREEN}╚════════════════════════════════════════╝${NC}"
        
        stop_services
        start_ml
        start_api
        
        echo ""
        echo -e "${GREEN}╔════════════════════════════════════════╗${NC}"
        echo -e "${GREEN}║        ENGRAM READY                    ║${NC}"
        echo -e "${GREEN}║                                        ║${NC}"
        echo -e "${GREEN}║  API:  http://localhost:8080           ║${NC}"
        echo -e "${GREEN}║  ML:   http://localhost:8081           ║${NC}"
        echo -e "${GREEN}║                                        ║${NC}"
        echo -e "${GREEN}║  Test: curl localhost:8080/health      ║${NC}"
        echo -e "${GREEN}╚════════════════════════════════════════╝${NC}"
        echo ""
        echo "Logs: logs/api.log, logs/ml.log"
        echo "Stop: ./start.sh --stop"
        ;;
esac
