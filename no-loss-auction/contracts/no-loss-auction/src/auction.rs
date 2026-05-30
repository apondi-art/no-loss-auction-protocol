use soroban_sdk::{Address, Env};

use crate::errors::AuctionError;
use crate::helpers::{auction_exists, current_time, load_auction, save_auction, transfer_token};
use crate::types::AuctionState;

// ── Create ───────────────────────────────────────────────────────────────────

/// Initialize a new auction.
///
/// - `seller`   : address that receives the winning bid (must sign)
/// - `token`    : SEP-41 token contract address used for bidding
/// - `min_bid`  : floor price; all bids must be at or above this value
/// - `deadline` : Unix timestamp after which the auction can be finalized
pub fn create(
    env: &Env,
    seller: Address,
    token: Address,
    min_bid: i128,
    deadline: u64,
) -> Result<(), AuctionError> {
    seller.require_auth();

    if auction_exists(env) {
        return Err(AuctionError::AlreadyExists);
    }

    if deadline <= current_time(env) {
        return Err(AuctionError::DeadlineInPast);
    }

    let auction = AuctionState {
        seller,
        token,
        min_bid,
        highest_bid: 0,
        highest_bidder: None,
        deadline,
        finalized: false,
        cancelled: false,
    };

    save_auction(env, &auction);
    Ok(())
}

// ── Finalize ─────────────────────────────────────────────────────────────────

/// Finalize the auction after its deadline.
///
/// Anyone may call this once the deadline has passed.
/// If there were bids, the highest bid is transferred to the seller.
/// If there were no bids, the auction simply closes with no transfers.
pub fn finalize(env: &Env) -> Result<(), AuctionError> {
    let mut auction = load_auction(env)?;

    if auction.finalized {
        return Err(AuctionError::AlreadyFinalized);
    }
    if auction.cancelled {
        return Err(AuctionError::AlreadyCancelled);
    }
    if current_time(env) <= auction.deadline {
        return Err(AuctionError::AuctionNotEnded);
    }

    // Transfer winning bid to seller only if there was at least one bid
    if auction.highest_bidder.is_some() {
        transfer_token(
            env,
            &auction.token,
            &env.current_contract_address(),
            &auction.seller,
            auction.highest_bid,
        );
    }

    auction.finalized = true;
    save_auction(env, &auction);
    Ok(())
}

// ── Cancel ───────────────────────────────────────────────────────────────────

/// Cancel the auction.
///
/// Only the seller can cancel, and only before any bids have been placed.
/// This prevents a seller from cancelling after receiving a high bid.
pub fn cancel(env: &Env, caller: Address) -> Result<(), AuctionError> {
    caller.require_auth();

    let mut auction = load_auction(env)?;

    if auction.finalized {
        return Err(AuctionError::AlreadyFinalized);
    }
    if auction.cancelled {
        return Err(AuctionError::AlreadyCancelled);
    }
    if caller != auction.seller {
        return Err(AuctionError::Unauthorized);
    }
    if auction.highest_bidder.is_some() {
        return Err(AuctionError::HasBids);
    }

    auction.cancelled = true;
    save_auction(env, &auction);
    Ok(())
}
