# Verifiable Pong - RISC Zero

A proof-of-concept Pong game where gameplay is verified using zero-knowledge proofs via RISC Zero zkVM. The system generates cryptographic proofs that verify game physics and determine winners without revealing all game inputs.

## Architecture

- **HTML5 Pong Client**: Browser-based game that sends frame data via WebSocket
- **Host Server**: WebSocket server that collects game inputs and generates proofs
- **Guest Verifier**: RISC-V program that runs in zkVM to verify game physics
- **Proof Export**: Generates Groth16 proofs (BN254 curve) exportable as JSON

## Prerequisites

1. **Install Rust**
   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

2. **Install RISC Zero toolchain**
   ```bash
   cargo install cargo-risczero
   cargo risczero install
   ```

3. **Docker** (optional, for Groth16 proof generation)
   - Required only if you want to generate Groth16 proofs
   - Install from https://www.docker.com/

## Building

```bash
# Build all components
cargo build

# Build in release mode for better performance
cargo build --release
```

## Running

### 1. Start the Host Server

```bash
# Start the server with physics verification
./run.sh

# Or manually:
cargo run --release --bin host

# Options:
DISABLE_GPU=1 ./run.sh    # Force CPU-only mode
RUST_LOG=debug ./run.sh   # Detailed logging
```

The server will start on `ws://127.0.0.1:8080`

### 2. Play the Game

Open `pong.html` in a web browser:
```bash
open pong.html  # macOS
xdg-open pong.html  # Linux
# Or just double-click the file
```

### 3. Game Controls

- **Player 1**: W (up) / S (down)
- **Player 2**: Arrow Up / Arrow Down
- **AI Toggle**: Toggle AI control for Player 2
- **Start Game**: Click "Start Game" button
- **Reset**: Click "Reset" button

### 4. How to Play

1. Click "Start Game" to begin a new session
2. Play until one player reaches 11 points
3. When the game ends, the server automatically:
   - Verifies all game physics
   - Generates a zero-knowledge proof
   - Saves proof data to `data/sessions/{session_id}/`

## Proof Output

After a game completes, proof files are saved in:

```
data/sessions/{session_id}/
├── metadata.json          # Game metadata and winner
├── receipt.bin            # Succinct proof (default)
└── (if ENABLE_GROTH16=1)
    ├── verification_key.json  # Groth16 verification key
    ├── proof.json            # Groth16 proof
    └── public_inputs.json    # Public inputs (winner)
```

### Metadata Format
```json
{
  "session_id": "game_1234567890_abc123",
  "winner": 1,
  "final_score1": 11,
  "final_score2": 9,
  "proof_type": "groth16_bn254",
  "valid": true
}
```

### Public Inputs Format
```json
{
  "values": ["0x..."] // Journal commitment hash
}
```

## Physics Verification

The guest verifier checks:
- Paddle positions stay within bounds
- Ball velocity remains reasonable
- Score increments are valid (only +1 at a time)
- Ball position correlates with scoring events
- No teleportation or impossible moves
- Final scores match claimed winner

## Technical Details

- **Curve**: BN254 (not BLS12-381)
- **Proof Pipeline**: Composite → Succinct → Groth16
- **Frame Batching**: Sends updates every 10 frames to reduce traffic
- **Session Management**: Each game has a unique session ID
- **Concurrent Games**: Server supports multiple simultaneous games

## Development

### Project Structure
```
├── host/                   # WebSocket server and proof generation
│   ├── src/
│   │   ├── main.rs        # Server entry point
│   │   ├── pong.rs        # Game types and constants
│   │   └── proof_export.rs # Groth16 JSON serialization
├── methods/               # RISC Zero guest programs
│   ├── guest/
│   │   └── src/bin/
│   │       └── pong_verifier.rs  # Physics verification
├── pong.html             # Browser game client
└── data/                 # Generated proofs (created at runtime)
```

### Customization

- **Game Constants**: Edit `host/src/pong.rs` and `pong.html`
- **Physics Rules**: Modify `methods/guest/src/bin/pong_verifier.rs`
- **Proof Format**: Update `host/src/proof_export.rs`

## Troubleshooting

### "Not connected to prover"
- Ensure the host server is running (`cargo run --bin host`)
- Check the browser console for WebSocket errors
- Verify port 8080 is not in use

### Proof generation fails
- Check Docker is running (if using ENABLE_GROTH16=1)
- Ensure sufficient memory (proofs can be memory-intensive)
- Review server logs for detailed error messages

### Build errors
- Run `cargo risczero install` to ensure RISC Zero toolchain is installed
- Update Rust: `rustup update`
- Clear build cache: `cargo clean`

## Performance & Features

### What's Being Verified
The system uses **event-based physics verification** to ensure fair play:
- Ball trajectory follows physics laws (distance = velocity × time)
- Paddle movement stays within speed limits
- Scoring only happens when ball crosses goal line
- No teleportation or impossible moves
- Typically verifies 50-100 events instead of 3000+ frames

### Performance
- **Proof Time**: 30-60 seconds (typical game)
- **With GPU**: 5-15 seconds (auto-detected)
- **Events Processed**: ~50-100 per game
- **Data Reduction**: 30-60x less than frame-by-frame

### Progress Tracking
The web interface shows real-time progress:
- Progress bar with percentage
- Current operation status
- Estimated time remaining
- Final verification results

### Anti-Cheat Detection
The verifier detects:
- Ball teleportation
- Paddle speed hacking
- Score manipulation
- Invalid physics
- Time manipulation

## Security Considerations

This is a proof-of-concept demonstration. In production:
- Implement proper session authentication
- Add rate limiting for WebSocket connections
- Validate all inputs server-side
- Use secure WebSocket (wss://) with TLS
- Store verification keys securely
- Implement replay protection

## License

MIT