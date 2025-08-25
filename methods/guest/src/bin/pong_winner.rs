// Lightweight winner verifier - only checks final scores
use risc0_zkvm::guest::env;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimplePongResult {
    pub session_id: String,
    pub final_score1: u8,
    pub final_score2: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WinnerOutput {
    pub session_id: String,
    pub winner: u8,
    pub final_score1: u8,
    pub final_score2: u8,
}

const WINNING_SCORE: u8 = 11;

fn main() {
    // Read simple result from host
    let result: SimplePongResult = env::read();
    
    // Determine winner based on scores
    let winner = if result.final_score1 >= WINNING_SCORE {
        1
    } else if result.final_score2 >= WINNING_SCORE {
        2
    } else {
        0 // No winner
    };
    
    // Create output
    let output = WinnerOutput {
        session_id: result.session_id,
        winner,
        final_score1: result.final_score1,
        final_score2: result.final_score2,
    };
    
    // Commit public output
    env::commit(&output);
}