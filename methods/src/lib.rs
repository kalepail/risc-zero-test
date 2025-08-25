// This file will include the generated methods via build.rs
// After building, it will export constants like GAME_INPUTS_ELF and GAME_INPUTS_ID
include!(concat!(env!("OUT_DIR"), "/methods.rs"));


