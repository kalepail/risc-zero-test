mod pong;
mod physics;
mod proof_export;

use anyhow::Result;
use futures::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::{Mutex, mpsc};
use tokio_tungstenite::tungstenite::Message;
use tracing::{error, info, warn};

use risc0_zkvm::{default_prover, ExecutorEnv, ProverOpts};

use methods::{PONG_PHYSICS_ELF, PONG_PHYSICS_ID};
use pong::{GameSession, PongInput};
use physics::{extract_physics_events, estimate_proof_time, PhysicsOutput};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
enum ClientMessage {
    #[serde(rename = "session_start")]
    SessionStart { session_id: String },
    
    #[serde(rename = "game_input")]
    GameInput {
        session_id: String,
        frame: u64,
        player1_y: i32,
        player2_y: i32,
        ball_x: i32,
        ball_y: i32,
        ball_vx: i32,
        ball_vy: i32,
        score1: u8,
        score2: u8,
    },
    
    #[serde(rename = "session_end")]
    SessionEnd {
        session_id: String,
        winner: u8,
        final_score1: u8,
        final_score2: u8,
        inputs: Vec<PongInput>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
enum ServerMessage {
    #[serde(rename = "session_created")]
    SessionCreated { session_id: String },
    
    #[serde(rename = "proof_progress")]
    ProofProgress {
        session_id: String,
        percent: u8,
        message: String,
        estimated_remaining: Option<f64>, // seconds
    },
    
    #[serde(rename = "proof_complete")]
    ProofComplete {
        session_id: String,
        winner: u8,
        proof_time: f64, // seconds
        events_verified: usize,
        valid: bool,
    },
    
    #[serde(rename = "error")]
    Error { message: String },
}

type Sessions = Arc<Mutex<HashMap<String, GameSession>>>;
type Connections = Arc<Mutex<HashMap<String, mpsc::UnboundedSender<ServerMessage>>>>;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("host=info".parse()?)
        )
        .init();

    info!("Starting Pong server with physics verification");
    info!("GPU acceleration: {}", check_gpu_available());

    let sessions: Sessions = Arc::new(Mutex::new(HashMap::new()));
    let connections: Connections = Arc::new(Mutex::new(HashMap::new()));

    // WebSocket server
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 8080)).await?;
    info!("WebSocket server listening on ws://127.0.0.1:8080");
    info!("Open pong.html in a browser to play the game");

    loop {
        let (stream, addr) = listener.accept().await?;
        let sessions = sessions.clone();
        let connections = connections.clone();
        
        tokio::spawn(async move {
            info!(?addr, "New WebSocket connection");
            
            let ws_stream = match tokio_tungstenite::accept_async(stream).await {
                Ok(s) => s,
                Err(e) => {
                    error!(?e, "WebSocket handshake failed");
                    return;
                }
            };
            
            let (mut write, mut read) = ws_stream.split();
            let (tx, mut rx) = mpsc::unbounded_channel();
            let connection_id = format!("{}", addr);
            
            // Store connection for progress updates
            connections.lock().await.insert(connection_id.clone(), tx.clone());
            
            // Handle outgoing messages
            let connection_id_clone = connection_id.clone();
            let connections_clone = connections.clone();
            tokio::spawn(async move {
                while let Some(msg) = rx.recv().await {
                    let json = serde_json::to_string(&msg).unwrap();
                    if write.send(Message::Text(json)).await.is_err() {
                        break;
                    }
                }
                connections_clone.lock().await.remove(&connection_id_clone);
            });
            
            // Handle incoming messages
            let mut current_session_id = None;
            while let Some(msg) = read.next().await {
                match msg {
                    Ok(Message::Text(txt)) => {
                        match serde_json::from_str::<ClientMessage>(&txt) {
                            Ok(client_msg) => {
                                match handle_client_message(
                                    client_msg,
                                    &sessions,
                                    &tx,
                                    &mut current_session_id,
                                ).await {
                                    Ok(_) => {},
                                    Err(e) => {
                                        error!(?e, "Error handling message");
                                        let _ = tx.send(ServerMessage::Error {
                                            message: format!("{}", e)
                                        });
                                    }
                                }
                            }
                            Err(e) => {
                                warn!(?e, "Failed to parse client message");
                            }
                        }
                    }
                    Ok(Message::Close(_)) => {
                        info!("WebSocket connection closed");
                        break;
                    }
                    Err(e) => {
                        error!(?e, "WebSocket error");
                        break;
                    }
                    _ => {}
                }
            }
            
            // Clean up connection
            connections.lock().await.remove(&connection_id);
        });
    }
}

async fn handle_client_message(
    msg: ClientMessage,
    sessions: &Sessions,
    tx: &mpsc::UnboundedSender<ServerMessage>,
    current_session_id: &mut Option<String>,
) -> Result<()> {
    match msg {
        ClientMessage::SessionStart { session_id } => {
            info!(%session_id, "Starting new game session");
            
            let session = GameSession {
                session_id: session_id.clone(),
                inputs: Vec::new(),
                final_score1: 0,
                final_score2: 0,
                winner: None,
            };
            
            sessions.lock().await.insert(session_id.clone(), session);
            *current_session_id = Some(session_id.clone());
            
            tx.send(ServerMessage::SessionCreated { session_id })?;
        }
        
        ClientMessage::GameInput { session_id, frame, player1_y, player2_y, ball_x, ball_y, ball_vx, ball_vy, score1, score2 } => {
            // Store all inputs for event extraction
            let input = PongInput {
                frame,
                player1_y,
                player2_y,
                ball_x,
                ball_y,
                ball_vx,
                ball_vy,
                score1,
                score2,
            };
            
            let mut sessions = sessions.lock().await;
            if let Some(session) = sessions.get_mut(&session_id) {
                session.inputs.push(input);
                session.final_score1 = score1.max(session.final_score1);
                session.final_score2 = score2.max(session.final_score2);
            }
        }
        
        ClientMessage::SessionEnd { session_id, winner, final_score1, final_score2, inputs } => {
            info!(%session_id, %winner, %final_score1, %final_score2, "Game session ended");
            
            let mut sessions_lock = sessions.lock().await;
            
            // Update or create session with final data
            let session = sessions_lock.entry(session_id.clone()).or_insert(GameSession {
                session_id: session_id.clone(),
                inputs: Vec::new(),
                final_score1: 0,
                final_score2: 0,
                winner: None,
            });
            
            // Use provided inputs if available
            if !inputs.is_empty() {
                session.inputs = inputs;
            }
            
            session.final_score1 = final_score1;
            session.final_score2 = final_score2;
            session.winner = Some(winner);
            
            let session_clone = session.clone();
            drop(sessions_lock);
            
            // Generate proof with progress updates
            let tx_clone = tx.clone();
            tokio::spawn(async move {
                match prove_game_with_progress(session_clone, tx_clone).await {
                    Ok(_) => {
                        info!(%session_id, "Proof generation completed");
                    }
                    Err(e) => {
                        error!(?e, %session_id, "Failed to generate proof");
                    }
                }
            });
        }
    }
    
    Ok(())
}

async fn prove_game_with_progress(
    session: GameSession, 
    tx: mpsc::UnboundedSender<ServerMessage>
) -> Result<()> {
    let start_time = Instant::now();
    let session_id = session.session_id.clone();
    
    // Send initial progress
    tx.send(ServerMessage::ProofProgress {
        session_id: session_id.clone(),
        percent: 0,
        message: "Extracting physics events...".to_string(),
        estimated_remaining: None,
    })?;
    
    // Extract physics events
    let physics_session = extract_physics_events(&session);
    let event_count = physics_session.events.len();
    info!("Extracted {} physics events from {} frames", event_count, session.inputs.len());
    
    // Estimate time
    let gpu_available = check_gpu_available();
    let estimated_time = estimate_proof_time(event_count, gpu_available);
    
    tx.send(ServerMessage::ProofProgress {
        session_id: session_id.clone(),
        percent: 10,
        message: format!("Processing {} events...", event_count),
        estimated_remaining: Some(estimated_time),
    })?;
    
    tx.send(ServerMessage::ProofProgress {
        session_id: session_id.clone(),
        percent: 20,
        message: "Initializing prover...".to_string(),
        estimated_remaining: Some(estimated_time * 0.8),
    })?;
    
    // Select best prover options
    let prover_opts = get_best_prover_opts();
    info!("Using prover mode: {:?}", if gpu_available { "GPU" } else { "CPU" });
    
    tx.send(ServerMessage::ProofProgress {
        session_id: session_id.clone(),
        percent: 30,
        message: "Generating proof...".to_string(),
        estimated_remaining: Some(estimated_time * 0.7),
    })?;
    
    // Generate proof in blocking task (ExecutorEnv and Prover are not Send)
    let proof_handle = tokio::task::spawn_blocking(move || -> Result<_> {
        let env = ExecutorEnv::builder()
            .write(&physics_session)?
            .build()?;
        
        let prover = default_prover();
        Ok(prover.prove_with_opts(env, PONG_PHYSICS_ELF, &prover_opts)?)
    });
    
    // Send periodic progress updates while proving (every 500ms)
    let mut update_count = 0;
    let mut last_progress_time = Instant::now();
    
    while !proof_handle.is_finished() {
        tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
        
        // Calculate progress based on actual elapsed time vs estimated time
        let elapsed = start_time.elapsed().as_secs_f64();
        
        // Use a more realistic progress curve: 
        // - 0-30%: Initial setup (already done)
        // - 30-85%: Main proving work
        // - 85-90%: Final steps
        let progress_ratio = elapsed / estimated_time;
        let progress_percent = if progress_ratio < 0.1 {
            30 + (progress_ratio * 100.0) as u8
        } else if progress_ratio < 1.5 {
            // Linear progress from 30% to 85% over the estimated time
            (30.0 + (55.0 * progress_ratio.min(1.0))) as u8
        } else {
            // Slow progress from 85% to 90% if taking longer than estimated
            (85.0 + (5.0 * ((progress_ratio - 1.0) / 0.5).min(1.0))) as u8
        };
        
        // Calculate remaining time more accurately
        let remaining = if progress_percent < 85 {
            // Use linear extrapolation for main work
            let work_done_ratio = (progress_percent - 30) as f64 / 55.0;
            if work_done_ratio > 0.0 {
                let total_estimated = elapsed / work_done_ratio;
                (total_estimated - elapsed).max(1.0)
            } else {
                estimated_time - elapsed
            }
        } else {
            // Final steps usually quick
            2.0
        };
        
        update_count += 1;
        
        // Vary the message to show activity
        let message = match update_count % 4 {
            0 => format!("Proving physics validity... ({} events)", event_count),
            1 => "Verifying ball trajectories...".to_string(),
            2 => "Checking collision events...".to_string(),
            _ => "Validating game state...".to_string(),
        };
        
        // Only send updates if enough time has passed to avoid flooding
        if last_progress_time.elapsed().as_millis() >= 450 {
            tx.send(ServerMessage::ProofProgress {
                session_id: session_id.clone(),
                percent: progress_percent.min(90), // Cap at 90% until actually done
                message,
                estimated_remaining: Some(remaining),
            })?;
            last_progress_time = Instant::now();
        }
    }
    
    // Get proof result
    let prove_info = match proof_handle.await? {
        Ok(info) => info,
        Err(e) => return Err(e),
    };
    let receipt = prove_info.receipt;
    
    tx.send(ServerMessage::ProofProgress {
        session_id: session_id.clone(),
        percent: 95,
        message: "Verifying proof...".to_string(),
        estimated_remaining: Some(1.0),
    })?;
    
    // Verify proof
    receipt.verify(PONG_PHYSICS_ID)?;
    
    // Decode output
    let output: PhysicsOutput = receipt.journal.decode()?;
    
    // Save proof
    let proof_path = format!("data/sessions/{}", session_id);
    std::fs::create_dir_all(&proof_path)?;
    
    let receipt_path = format!("{}/receipt.bin", proof_path);
    std::fs::write(&receipt_path, bincode::serialize(&receipt)?)?;
    
    // Save metadata
    let metadata = serde_json::json!({
        "session_id": session_id,
        "winner": output.winner,
        "final_score1": output.final_score1,
        "final_score2": output.final_score2,
        "valid": output.valid,
        "events_verified": output.events_verified,
        "cheating_detected": output.cheating_detected,
        "proof_time": start_time.elapsed().as_secs_f64(),
        "gpu_used": gpu_available,
    });
    
    std::fs::write(
        format!("{}/metadata.json", proof_path),
        serde_json::to_string_pretty(&metadata)?
    )?;
    
    // Send completion
    let proof_time = start_time.elapsed().as_secs_f64();
    tx.send(ServerMessage::ProofComplete {
        session_id: session_id.clone(),
        winner: output.winner,
        proof_time,
        events_verified: output.events_verified,
        valid: output.valid,
    })?;
    
    info!(
        "Proof complete in {:.1}s - Winner: {}, Valid: {}, Events: {}",
        proof_time, output.winner, output.valid, output.events_verified
    );
    
    if let Some(cheating) = output.cheating_detected {
        warn!("Cheating detected: {}", cheating);
    }
    
    Ok(())
}

fn check_gpu_available() -> bool {
    // Check if GPU is explicitly disabled
    if std::env::var("DISABLE_GPU").is_ok() {
        return false;
    }
    
    // Check for CUDA
    if std::env::var("CUDA_VISIBLE_DEVICES").is_ok() {
        return true;
    }
    
    // On macOS, Metal is available but we're not using it
    // (ProverOpts::fast() is CPU mode, not Metal GPU)
    #[cfg(target_os = "macos")]
    {
        return false; // Return false since we're not actually using Metal
    }
    
    #[cfg(not(target_os = "macos"))]
    false
}

fn get_best_prover_opts() -> ProverOpts {
    if std::env::var("DISABLE_GPU").is_ok() {
        return ProverOpts::fast();
    }
    
    // Try GPU options
    #[cfg(feature = "cuda")]
    if check_gpu_available() {
        return ProverOpts::cuda();
    }
    
    #[cfg(target_os = "macos")]
    return ProverOpts::fast(); // Metal is available but using fast CPU mode for now
    
    #[cfg(not(target_os = "macos"))]
    ProverOpts::fast()
}