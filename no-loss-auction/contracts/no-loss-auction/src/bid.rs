use soroban_sdk::{Address, Env};

use crate::errors::AuctionError;
use crate::helpers::{current_time, load_auction, save_auction, transfer_token};

// ── Place bid ────────────────────────────────────────────────────────────────

/// Place a bid on the active auction.
///
/// Flow:
/// 1. Validate auction is open and amount is high enough.
/// 2. Automatically refund the previous highest bidder (no-loss guarantee).
/// 3. Transfer `amount` tokens from `bidder` into the contract escrow.
/// 4. Record `bidder` as the new highest bidder.
///
/// The `bidder` must authorize both this call and the token transfer sub-call
/// by signing the full auth tree (handled by Freighter on the frontend).
pub fn place(env: &Env, bidder: Address, amount: i128) -> Result<(), AuctionError> {
    bidder.require_auth();

    let mut auction = load_auction(env)?;

    if auction.cancelled {
        return Err(AuctionError::AlreadyCancelled);
    }
    if auction.finalized {
        return Err(AuctionError::AlreadyFinalized);
    }
    if current_time(env) > auction.deadline {
        return Err(AuctionError::AuctionEnded);
    }

    // Amount must beat the current highest bid AND meet the minimum
    if amount < auction.min_bid || amount <= auction.highest_bid {
        return Err(AuctionError::BidTooLow);
    }

    // ── No-loss: refund the previous highest bidder ──────────────────────────
    // This is the core "no-loss" guarantee: the previous bidder is made whole
    // before the new bid is accepted.
    if let Some(prev_bidder) = auction.highest_bidder.clone() {
        transfer_token(
            env,
            &auction.token,
            &env.current_contract_address(), // contract holds the escrow
            &prev_bidder,
            auction.highest_bid,
        );
    }

    // ── Accept new bid: pull tokens from bidder into contract escrow ─────────
    transfer_token(
        env,
        &auction.token,
        &bidder,
        &env.current_contract_address(),
        amount,
    );

    // Update state
    auction.highest_bid = amount;
    auction.highest_bidder = Some(bidder);
    save_auction(env, &auction);

    Ok(())
}
