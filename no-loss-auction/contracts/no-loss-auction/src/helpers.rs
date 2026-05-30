use soroban_sdk::{Address, Env};
use soroban_sdk::token::Client as TokenClient;

use crate::errors::AuctionError;
use crate::types::{AuctionState, DataKey, LEDGER_BUMP, LEDGER_THRESHOLD};

// ── Storage helpers ──────────────────────────────────────────────────────────

/// Load the auction from persistent storage.
/// Returns `AuctionError::NotFound` if none exists.
pub fn load_auction(env: &Env) -> Result<AuctionState, AuctionError> {
    env.storage()
        .persistent()
        .get(&DataKey::Auction)
        .ok_or(AuctionError::NotFound)
}

/// Persist the auction state and bump its TTL so it doesn't expire.
pub fn save_auction(env: &Env, auction: &AuctionState) {
    env.storage().persistent().set(&DataKey::Auction, auction);
    env.storage()
        .persistent()
        .extend_ttl(&DataKey::Auction, LEDGER_THRESHOLD, LEDGER_BUMP);
}

/// Check whether an auction entry exists in storage (without loading full state).
pub fn auction_exists(env: &Env) -> bool {
    env.storage().persistent().has(&DataKey::Auction)
}

// ── Token helpers ────────────────────────────────────────────────────────────

/// Transfer SEP-41 tokens from `from` to `to`.
/// `from` must have already authorized this call.
pub fn transfer_token(env: &Env, token: &Address, from: &Address, to: &Address, amount: i128) {
    TokenClient::new(env, token).transfer(from, to, &amount);
}

// ── Time helpers ─────────────────────────────────────────────────────────────

/// Returns the current ledger timestamp in seconds (Unix epoch).
pub fn current_time(env: &Env) -> u64 {
    env.ledger().timestamp()
}
