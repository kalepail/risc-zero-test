use risc0_zkvm::guest::env;
use serde::{Deserialize, Serialize};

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

// Game constants
const CANVAS_WIDTH: i32 = 800;
const CANVAS_HEIGHT: i32 = 400;
const PADDLE_HEIGHT: i32 = 80;
const MAX_PADDLE_SPEED: i32 = 10; // pixels per frame
const MAX_BALL_SPEED: i32 = 20;
const WINNING_SCORE: u8 = 11;
const POSITION_TOLERANCE: i32 = 50; // Allow some tolerance for network lag

fn main() {
    // Read physics session from host
    let session: PhysicsSession = env::read();
    
    let mut valid = true;
    let mut cheating_detected: Option<String> = None;
    let mut current_score1 = 0u8;
    let mut current_score2 = 0u8;
    
    // Verify each event and transitions between events
    for i in 0..session.events.len() {
        let event = &session.events[i];
        
        // Verify scores only increase
        if event.score1 < current_score1 || event.score2 < current_score2 {
            valid = false;
            cheating_detected = Some(format!("Score decreased at frame {}", event.frame));
            break;
        }
        
        // Always update current scores to track them
        current_score1 = event.score1;
        current_score2 = event.score2;
        
        // Verify paddle positions are within bounds
        if event.paddle1_y < 0 || event.paddle1_y > CANVAS_HEIGHT - PADDLE_HEIGHT ||
           event.paddle2_y < 0 || event.paddle2_y > CANVAS_HEIGHT - PADDLE_HEIGHT {
            valid = false;
            cheating_detected = Some(format!("Paddle out of bounds at frame {}", event.frame));
            break;
        }
        
        // Verify ball velocity is reasonable
        if event.ball_vel.0.abs() > MAX_BALL_SPEED || event.ball_vel.1.abs() > MAX_BALL_SPEED {
            valid = false;
            cheating_detected = Some(format!("Ball speed too high at frame {}", event.frame));
            break;
        }
        
        // Verify physics between consecutive events
        if i > 0 {
            let prev_event = &session.events[i - 1];
            let frames_elapsed = event.frame - prev_event.frame;
            
            if frames_elapsed > 0 {
                // Verify paddle movement speed
                let paddle1_delta = (event.paddle1_y - prev_event.paddle1_y).abs();
                let paddle2_delta = (event.paddle2_y - prev_event.paddle2_y).abs();
                
                let max_allowed_movement = (MAX_PADDLE_SPEED * frames_elapsed as i32) + 5; // Small tolerance
                
                if paddle1_delta > max_allowed_movement || paddle2_delta > max_allowed_movement {
                    valid = false;
                    cheating_detected = Some(format!("Paddle moved too fast between frames {} and {}", prev_event.frame, event.frame));
                    break;
                }
                
                // For non-collision events, verify ball traveled correct distance
                // Skip this check for GameStart and GameEnd events
                let is_special_event = matches!(event.event_type, 
                    EventType::PaddleHit { .. } | EventType::WallBounce { .. } | EventType::Score { .. } |
                    EventType::GameStart | EventType::GameEnd);
                
                if !is_special_event {
                    let expected_x = prev_event.ball_pos.0 + (prev_event.ball_vel.0 * frames_elapsed as i32);
                    let expected_y = prev_event.ball_pos.1 + (prev_event.ball_vel.1 * frames_elapsed as i32);
                    
                    let x_diff = (event.ball_pos.0 - expected_x).abs();
                    let y_diff = (event.ball_pos.1 - expected_y).abs();
                    
                    if x_diff > POSITION_TOLERANCE || y_diff > POSITION_TOLERANCE {
                        valid = false;
                        cheating_detected = Some(format!("Ball teleported at frame {}", event.frame));
                        break;
                    }
                }
            }
        }
        
        // Verify event-specific physics
        match &event.event_type {
            EventType::Score { player } => {
                // The ball position in score events is from BEFORE the reset (see physics.rs)
                // Verify ball was past the goal line (or very close due to frame timing)
                let valid_score = match player {
                    1 => event.ball_pos.0 > CANVAS_WIDTH - 150, // Ball crossed right goal
                    2 => event.ball_pos.0 < 150,                // Ball crossed left goal
                    _ => false,
                };
                
                if !valid_score {
                    valid = false;
                    cheating_detected = Some(format!("Invalid scoring position at frame {} (ball at x={})", 
                        event.frame, event.ball_pos.0));
                    break;
                }
                
                // Score tracking is now done for all events above
            }
            
            EventType::PaddleHit { player } => {
                // Verify ball was near the paddle
                let paddle_y = if *player == 1 { event.paddle1_y } else { event.paddle2_y };
                let ball_near_paddle = event.ball_pos.1 >= paddle_y - 10 && 
                                       event.ball_pos.1 <= paddle_y + PADDLE_HEIGHT + 10;
                
                if !ball_near_paddle {
                    valid = false;
                    cheating_detected = Some(format!("Paddle hit without ball contact at frame {}", event.frame));
                    break;
                }
            }
            
            EventType::WallBounce { wall } => {
                // Verify ball was near the wall (with tolerance for frame timing)
                let near_wall = match wall {
                    Wall::Top => event.ball_pos.1 <= 40,
                    Wall::Bottom => event.ball_pos.1 >= CANVAS_HEIGHT - 40,
                };
                
                if !near_wall {
                    valid = false;
                    cheating_detected = Some(format!("Wall bounce without wall contact at frame {} (ball y={})", 
                        event.frame, event.ball_pos.1));
                    break;
                }
            }
            
            _ => {} // GameStart, GameEnd don't need verification
        }
    }
    
    // Verify final scores match
    if valid && (current_score1 != session.final_score1 || current_score2 != session.final_score2) {
        valid = false;
        cheating_detected = Some("Final scores don't match events".to_string());
    }
    
    // Determine winner
    let winner = if session.final_score1 >= WINNING_SCORE {
        1
    } else if session.final_score2 >= WINNING_SCORE {
        2
    } else {
        0
    };
    
    // Create output
    let output = PhysicsOutput {
        session_id: session.session_id,
        winner,
        final_score1: session.final_score1,
        final_score2: session.final_score2,
        valid,
        events_verified: session.events.len(),
        cheating_detected,
    };
    
    // Commit public output
    env::commit(&output);
}