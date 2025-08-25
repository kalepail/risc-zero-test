use anyhow::Result;
use risc0_zkvm::{sha::Digestible, InnerReceipt, Receipt};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use tracing::info;

// JSON structures for Groth16 proof export
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofJson {
    pub pi_a: Vec<String>,
    pub pi_b: Vec<Vec<String>>,
    pub pi_c: Vec<String>,
    pub protocol: String,
    pub curve: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyingKeyJson {
    pub alpha: Vec<String>,
    pub beta: Vec<Vec<String>>,
    pub gamma: Vec<Vec<String>>,
    pub delta: Vec<Vec<String>>,
    pub gamma_abc: Vec<Vec<String>>,
    pub protocol: String,
    pub curve: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicInputsJson {
    pub values: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofExport {
    pub session_id: String,
    pub verification_key: VerifyingKeyJson,
    pub proof: ProofJson,
    pub public_inputs: PublicInputsJson,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameProofData {
    pub session_id: String,
    pub winner: u8,
    pub final_score1: u8,
    pub final_score2: u8,
    pub proof_type: String,
}

pub fn export_groth16_proof(
    session_id: &str,
    receipt: &Receipt,
    groth16_receipt: &Receipt,
) -> Result<()> {
    // Create data directory structure
    let base_path = format!("data/sessions/{}", session_id);
    fs::create_dir_all(&base_path)?;
    
    // Extract Groth16 seal
    let seal = match &groth16_receipt.inner {
        InnerReceipt::Groth16(inner) => &inner.seal,
        _ => anyhow::bail!("Expected Groth16 receipt"),
    };
    
    // Convert seal bytes to ProofJson
    // The seal contains the serialized proof
    let proof_bytes = seal.clone();
    let proof_json = deserialize_groth16_seal_to_proof(&proof_bytes)?;
    
    // Extract public inputs from the original receipt journal
    let public_inputs = extract_public_inputs(receipt)?;
    
    // Get verification key (this would normally be generated once during setup)
    let verification_key = get_or_generate_verification_key()?;
    
    // Save verification key
    let vk_path = format!("{}/verification_key.json", base_path);
    let vk_json = serde_json::to_string_pretty(&verification_key)?;
    fs::write(&vk_path, vk_json)?;
    info!("Saved verification key to {}", vk_path);
    
    // Save proof
    let proof_path = format!("{}/proof.json", base_path);
    let proof_json_str = serde_json::to_string_pretty(&proof_json)?;
    fs::write(&proof_path, proof_json_str)?;
    info!("Saved proof to {}", proof_path);
    
    // Save public inputs
    let public_path = format!("{}/public_inputs.json", base_path);
    let public_json = serde_json::to_string_pretty(&public_inputs)?;
    fs::write(&public_path, public_json)?;
    info!("Saved public inputs to {}", public_path);
    
    // Save metadata
    let metadata = GameProofData {
        session_id: session_id.to_string(),
        winner: extract_winner_from_journal(receipt)?,
        final_score1: extract_score1_from_journal(receipt)?,
        final_score2: extract_score2_from_journal(receipt)?,
        proof_type: "groth16_bn254".to_string(),
    };
    
    let metadata_path = format!("{}/metadata.json", base_path);
    let metadata_json = serde_json::to_string_pretty(&metadata)?;
    fs::write(&metadata_path, metadata_json)?;
    info!("Saved metadata to {}", metadata_path);
    
    Ok(())
}

fn deserialize_groth16_seal_to_proof(seal: &[u8]) -> Result<ProofJson> {
    // The Groth16 seal format from RISC Zero contains the proof points
    // This is a simplified extraction - in production you'd parse the exact format
    
    // For now, create a placeholder structure
    // In a real implementation, you would parse the seal bytes according to
    // the Groth16 proof format (two G1 points and one G2 point)
    
    let proof = ProofJson {
        pi_a: vec![
            hex::encode(&seal[0..32]),
            hex::encode(&seal[32..64]),
        ],
        pi_b: vec![
            vec![
                hex::encode(&seal[64..96]),
                hex::encode(&seal[96..128]),
            ],
            vec![
                hex::encode(&seal[128..160]),
                hex::encode(&seal[160..192]),
            ],
        ],
        pi_c: vec![
            hex::encode(&seal[192..224]),
            hex::encode(&seal[224..256]),
        ],
        protocol: "groth16".to_string(),
        curve: "bn254".to_string(),
    };
    
    Ok(proof)
}

fn extract_public_inputs(receipt: &Receipt) -> Result<PublicInputsJson> {
    // Extract the journal commitment as public input
    let journal_digest = receipt.journal.digest();
    
    let public_inputs = PublicInputsJson {
        values: vec![
            format!("0x{}", hex::encode(journal_digest.as_bytes())),
        ],
    };
    
    Ok(public_inputs)
}

fn extract_winner_from_journal(receipt: &Receipt) -> Result<u8> {
    // Decode the GameOutput from the journal
    let output: crate::pong::GameOutput = receipt.journal.decode()?;
    Ok(output.winner)
}

fn extract_score1_from_journal(receipt: &Receipt) -> Result<u8> {
    let output: crate::pong::GameOutput = receipt.journal.decode()?;
    Ok(output.final_score1)
}

fn extract_score2_from_journal(receipt: &Receipt) -> Result<u8> {
    let output: crate::pong::GameOutput = receipt.journal.decode()?;
    Ok(output.final_score2)
}

fn get_or_generate_verification_key() -> Result<VerifyingKeyJson> {
    // In production, this would be generated once during a trusted setup
    // For now, return a placeholder structure
    
    let vk = VerifyingKeyJson {
        alpha: vec![
            "0x0000000000000000000000000000000000000000000000000000000000000001".to_string(),
            "0x0000000000000000000000000000000000000000000000000000000000000002".to_string(),
        ],
        beta: vec![
            vec![
                "0x0000000000000000000000000000000000000000000000000000000000000003".to_string(),
                "0x0000000000000000000000000000000000000000000000000000000000000004".to_string(),
            ],
            vec![
                "0x0000000000000000000000000000000000000000000000000000000000000005".to_string(),
                "0x0000000000000000000000000000000000000000000000000000000000000006".to_string(),
            ],
        ],
        gamma: vec![
            vec![
                "0x0000000000000000000000000000000000000000000000000000000000000007".to_string(),
                "0x0000000000000000000000000000000000000000000000000000000000000008".to_string(),
            ],
            vec![
                "0x0000000000000000000000000000000000000000000000000000000000000009".to_string(),
                "0x000000000000000000000000000000000000000000000000000000000000000a".to_string(),
            ],
        ],
        delta: vec![
            vec![
                "0x000000000000000000000000000000000000000000000000000000000000000b".to_string(),
                "0x000000000000000000000000000000000000000000000000000000000000000c".to_string(),
            ],
            vec![
                "0x000000000000000000000000000000000000000000000000000000000000000d".to_string(),
                "0x000000000000000000000000000000000000000000000000000000000000000e".to_string(),
            ],
        ],
        gamma_abc: vec![
            vec![
                "0x000000000000000000000000000000000000000000000000000000000000000f".to_string(),
                "0x0000000000000000000000000000000000000000000000000000000000000010".to_string(),
            ],
            vec![
                "0x0000000000000000000000000000000000000000000000000000000000000011".to_string(),
                "0x0000000000000000000000000000000000000000000000000000000000000012".to_string(),
            ],
        ],
        protocol: "groth16".to_string(),
        curve: "bn254".to_string(),
    };
    
    Ok(vk)
}