use risc0_zkvm::guest::env;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PongInput {
    pub frame: u64,
    pub player1_y: i32,
    pub player2_y: i32,
    pub ball_x: i32,
    pub ball_y: i32,
    pub ball_vx: i32,
    pub ball_vy: i32,
    pub score1: u8,
    pub score2: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameSession {
    pub session_id: String,
    pub inputs: Vec<PongInput>,
    pub final_score1: u8,
    pub final_score2: u8,
    pub winner: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameOutput {
    pub session_id: String,
    pub winner: u8,
    pub final_score1: u8,
    pub final_score2: u8,
    pub num_frames: u64,
    pub valid: bool,
}

const CANVAS_WIDTH: i32 = 800;
const CANVAS_HEIGHT: i32 = 400;
const PADDLE_HEIGHT: i32 = 80;
const PADDLE_WIDTH: i32 = 10;
const BALL_SIZE: i32 = 10;
const WINNING_SCORE: u8 = 11;
const MAX_BALL_SPEED: i32 = 20;

fn main() {
    // Read game session from host
    let session: GameSession = env::read();
    
    // Verify game physics and determine winner
    let mut valid = true;
    let mut current_score1 = 0u8;
    let mut current_score2 = 0u8;
    let mut last_ball_x = CANVAS_WIDTH / 2;
    let mut last_ball_y = CANVAS_HEIGHT / 2;
    
    for (i, input) in session.inputs.iter().enumerate() {
        // Verify paddle positions are within bounds
        if input.player1_y < 0 || input.player1_y > CANVAS_HEIGHT - PADDLE_HEIGHT {
            valid = false;
            break;
        }
        if input.player2_y < 0 || input.player2_y > CANVAS_HEIGHT - PADDLE_HEIGHT {
            valid = false;
            break;
        }
        
        // Verify ball position is within reasonable bounds (allowing some overflow for scoring)
        if input.ball_x < -50 || input.ball_x > CANVAS_WIDTH + 50 {
            valid = false;
            break;
        }
        if input.ball_y < -50 || input.ball_y > CANVAS_HEIGHT + 50 {
            valid = false;
            break;
        }
        
        // Verify ball velocity is reasonable
        if input.ball_vx.abs() > MAX_BALL_SPEED || input.ball_vy.abs() > MAX_BALL_SPEED {
            valid = false;
            break;
        }
        
        // Verify score only increases by 1 at a time
        if input.score1 > current_score1 + 1 || input.score2 > current_score2 + 1 {
            valid = false;
            break;
        }
        
        // Verify scores don't decrease
        if input.score1 < current_score1 || input.score2 < current_score2 {
            valid = false;
            break;
        }
        
        // Check if ball crossed goal line for scoring
        if input.score1 > current_score1 {
            // Player 1 scored - ball should have been on right side
            if last_ball_x < CANVAS_WIDTH / 2 {
                valid = false;
                break;
            }
            current_score1 = input.score1;
        }
        
        if input.score2 > current_score2 {
            // Player 2 scored - ball should have been on left side
            if last_ball_x > CANVAS_WIDTH / 2 {
                valid = false;
                break;
            }
            current_score2 = input.score2;
        }
        
        // For non-first frames, verify ball movement is consistent with velocity
        if i > 0 {
            let expected_x = last_ball_x + input.ball_vx;
            let expected_y = last_ball_y + input.ball_vy;
            
            // Allow some tolerance for collision adjustments
            let x_diff = (input.ball_x - expected_x).abs();
            let y_diff = (input.ball_y - expected_y).abs();
            
            // High tolerance because of collision detection and scoring resets
            if x_diff > 100 && y_diff > 100 {
                // Likely a scoring reset, which is ok if score changed
                if input.score1 == current_score1 && input.score2 == current_score2 {
                    valid = false;
                    break;
                }
            }
        }
        
        last_ball_x = input.ball_x;
        last_ball_y = input.ball_y;
    }
    
    // Verify final scores match
    if valid && (current_score1 != session.final_score1 || current_score2 != session.final_score2) {
        valid = false;
    }
    
    // Determine winner
    let winner = if session.final_score1 >= WINNING_SCORE {
        1
    } else if session.final_score2 >= WINNING_SCORE {
        2
    } else {
        0 // No winner yet
    };
    
    // Verify claimed winner matches actual winner
    if valid && session.winner != Some(winner) && session.winner != None {
        valid = false;
    }
    
    // Create output
    let output = GameOutput {
        session_id: session.session_id.clone(),
        winner,
        final_score1: session.final_score1,
        final_score2: session.final_score2,
        num_frames: session.inputs.len() as u64,
        valid,
    };
    
    // Commit public output
    env::commit(&output);
}