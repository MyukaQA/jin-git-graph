#!/usr/bin/env bash
BIN="/home/mylian/pribadi/rust-git-graph/target/release/rust-git-graph"
LOG="/tmp/jingitgraph.log"

if ! pgrep -f "$BIN" >/dev/null 2>&1; then
  nohup "$BIN" > "$LOG" 2>&1 &
  sleep 0.5
fi

xdg-open "http://127.0.0.1:4190" >/dev/null 2>&1 &
