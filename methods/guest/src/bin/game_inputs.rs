use risc0_zkvm::guest::env;
use serde::{Deserialize, Serialize};
use sha2::Digest;
use sha2::Sha256;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameInput {
    pub player_id: u64,
    pub tick: u64,
    pub action: u32,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchInput {
    pub batch_id: u64,
    pub inputs: Vec<GameInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchOutput {
    pub batch_id: u64,
    pub digest: [u8; 32],
    pub num_inputs: u64,
}

fn sha256(bytes: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let out = hasher.finalize();
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&out);
    arr
}

fn main() {
    // Read a BatchInput from host
    let batch: BatchInput = env::read();
    // Hash each input deterministically by serde_json
    let mut hasher = Sha256::new();
    for input in &batch.inputs {
        let data = serde_json::to_vec(input).unwrap();
        hasher.update(data);
    }
    let digest = hasher.finalize();
    let mut digest_arr = [0u8; 32];
    digest_arr.copy_from_slice(&digest);
    let out = BatchOutput {
        batch_id: batch.batch_id,
        digest: digest_arr,
        num_inputs: batch.inputs.len() as u64,
    };
    // Commit public output
    env::commit(&out);
}


