use serde::{Deserialize, Serialize};
use crate::pong::{GameSession, CANVAS_WIDTH, CANVAS_HEIGHT, PADDLE_HEIGHT};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EventType {
    PaddleHit { player: u8 },
    WallBounce { wall: Wall },
    Score { player: u8 },
    GameStart,
    GameEnd,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Wall {
    Top,
    Bottom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhysicsEvent {
    pub frame: u64,
    pub event_type: EventType,
    pub ball_pos: (i32, i32),
    pub ball_vel: (i32, i32),
    pub paddle1_y: i32,
    pub paddle2_y: i32,
    pub score1: u8,
    pub score2: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhysicsSession {
    pub session_id: String,
    pub events: Vec<PhysicsEvent>,
    pub total_frames: u64,
    pub final_score1: u8,
    pub final_score2: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhysicsOutput {
    pub session_id: String,
    pub winner: u8,
    pub final_score1: u8,
    pub final_score2: u8,
    pub valid: bool,
    pub events_verified: usize,
    pub cheating_detected: Option<String>,
}

/// Extract physics events from raw frame data
pub fn extract_physics_events(session: &GameSession) -> PhysicsSession {
    let mut events = Vec::new();
    let mut last_score1 = 0;
    let mut last_score2 = 0;
    
    // Add game start event
    if let Some(first) = session.inputs.first() {
        events.push(PhysicsEvent {
            frame: first.frame,
            event_type: EventType::GameStart,
            ball_pos: (first.ball_x, first.ball_y),
            ball_vel: (first.ball_vx, first.ball_vy),
            paddle1_y: first.player1_y,
            paddle2_y: first.player2_y,
            score1: 0,
            score2: 0,
        });
    }
    
    // Process frames to find events
    for i in 1..session.inputs.len() {
        let prev = &session.inputs[i - 1];
        let curr = &session.inputs[i];
        
        // Check for scoring events
        if curr.score1 > last_score1 {
            // Use previous frame's ball position since ball resets after scoring
            events.push(PhysicsEvent {
                frame: curr.frame,
                event_type: EventType::Score { player: 1 },
                ball_pos: (prev.ball_x, prev.ball_y), // Use position BEFORE reset
                ball_vel: (curr.ball_vx, curr.ball_vy),
                paddle1_y: curr.player1_y,
                paddle2_y: curr.player2_y,
                score1: curr.score1,
                score2: curr.score2,
            });
            last_score1 = curr.score1;
        }
        
        if curr.score2 > last_score2 {
            // Use previous frame's ball position since ball resets after scoring
            events.push(PhysicsEvent {
                frame: curr.frame,
                event_type: EventType::Score { player: 2 },
                ball_pos: (prev.ball_x, prev.ball_y), // Use position BEFORE reset
                ball_vel: (curr.ball_vx, curr.ball_vy),
                paddle1_y: curr.player1_y,
                paddle2_y: curr.player2_y,
                score1: curr.score1,
                score2: curr.score2,
            });
            last_score2 = curr.score2;
        }
        
        // Check for wall bounces (velocity Y changes sign)
        if prev.ball_vy != 0 && curr.ball_vy != 0 && 
           (prev.ball_vy > 0) != (curr.ball_vy > 0) {
            // Only record as wall bounce if ball is actually near a wall
            if curr.ball_y <= 30 {
                events.push(PhysicsEvent {
                    frame: curr.frame,
                    event_type: EventType::WallBounce { wall: Wall::Top },
                    ball_pos: (curr.ball_x, curr.ball_y),
                    ball_vel: (curr.ball_vx, curr.ball_vy),
                    paddle1_y: curr.player1_y,
                    paddle2_y: curr.player2_y,
                    score1: curr.score1,
                    score2: curr.score2,
                });
            } else if curr.ball_y >= CANVAS_HEIGHT - 30 {
                events.push(PhysicsEvent {
                    frame: curr.frame,
                    event_type: EventType::WallBounce { wall: Wall::Bottom },
                    ball_pos: (curr.ball_x, curr.ball_y),
                    ball_vel: (curr.ball_vx, curr.ball_vy),
                    paddle1_y: curr.player1_y,
                    paddle2_y: curr.player2_y,
                    score1: curr.score1,
                    score2: curr.score2,
                });
            }
            // If velocity changed but ball isn't near wall, it might be a paddle hit
            // Don't record it as a wall bounce
        }
        
        // Check for paddle hits (velocity X changes sign)
        if prev.ball_vx != 0 && curr.ball_vx != 0 && 
           (prev.ball_vx > 0) != (curr.ball_vx > 0) {
            // Determine which paddle based on ball position
            let player = if curr.ball_x < CANVAS_WIDTH / 2 { 1 } else { 2 };
            
            // Only count as paddle hit if ball is near paddle
            let paddle_y = if player == 1 { curr.player1_y } else { curr.player2_y };
            if curr.ball_y >= paddle_y && curr.ball_y <= paddle_y + PADDLE_HEIGHT {
                events.push(PhysicsEvent {
                    frame: curr.frame,
                    event_type: EventType::PaddleHit { player },
                    ball_pos: (curr.ball_x, curr.ball_y),
                    ball_vel: (curr.ball_vx, curr.ball_vy),
                    paddle1_y: curr.player1_y,
                    paddle2_y: curr.player2_y,
                    score1: curr.score1,
                    score2: curr.score2,
                });
            }
        }
    }
    
    // Add game end event
    if let Some(last) = session.inputs.last() {
        events.push(PhysicsEvent {
            frame: last.frame,
            event_type: EventType::GameEnd,
            ball_pos: (last.ball_x, last.ball_y),
            ball_vel: (last.ball_vx, last.ball_vy),
            paddle1_y: last.player1_y,
            paddle2_y: last.player2_y,
            score1: session.final_score1,
            score2: session.final_score2,
        });
    }
    
    PhysicsSession {
        session_id: session.session_id.clone(),
        events,
        total_frames: session.inputs.last().map(|i| i.frame).unwrap_or(0),
        final_score1: session.final_score1,
        final_score2: session.final_score2,
    }
}

/// Estimate proof generation time based on event count
pub fn estimate_proof_time(event_count: usize, gpu_available: bool) -> f64 {
    // More realistic estimates based on observed performance
    if gpu_available {
        // GPU: ~5-15 seconds for typical game
        let base_time = 3.0; // Base overhead
        let per_event = 0.08; // Faster per-event processing
        base_time + (event_count as f64 * per_event)
    } else {
        // CPU: ~15-60 seconds for typical game
        let base_time = 8.0; // Higher base overhead
        let per_event = 0.4; // Slower per-event processing
        base_time + (event_count as f64 * per_event)
    }
}