#!/bin/bash

echo "Starting Pong Server with Physics Verification"
echo "=============================================="
echo ""
echo "Features:"
echo "  - Event-based physics verification (~30-60s)"
echo "  - Progress bar with time estimates"
echo "  - GPU acceleration (auto-detected)"
echo "  - Anti-cheat detection"
echo ""
echo "Options:"
echo "  - Disable GPU:  DISABLE_GPU=1 ./run.sh"
echo "  - Debug mode:   RUST_LOG=debug ./run.sh"
echo ""
echo "Starting server..."
echo ""

# Run with release optimizations
RUST_LOG=${RUST_LOG:-info} DISABLE_GPU=0 cargo run --release --bin host