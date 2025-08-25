use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PongInput {
    pub frame: u64,
    pub player1_y: i32,    // Paddle Y position (pixels)
    pub player2_y: i32,    // Paddle Y position (pixels)
    pub ball_x: i32,       // Ball X position (pixels)
    pub ball_y: i32,       // Ball Y position (pixels)
    pub ball_vx: i32,      // Ball X velocity (pixels/frame)
    pub ball_vy: i32,      // Ball Y velocity (pixels/frame)
    pub score1: u8,        // Player 1 score
    pub score2: u8,        // Player 2 score
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameSession {
    pub session_id: String,
    pub inputs: Vec<PongInput>,
    pub final_score1: u8,
    pub final_score2: u8,
    pub winner: Option<u8>, // 1 or 2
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

// Game constants
pub const CANVAS_WIDTH: i32 = 800;
pub const CANVAS_HEIGHT: i32 = 400;
pub const PADDLE_HEIGHT: i32 = 80;
pub const PADDLE_WIDTH: i32 = 10;
pub const BALL_SIZE: i32 = 10;
pub const WINNING_SCORE: u8 = 11;