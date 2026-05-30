#![no_std]

mod auction;
mod bid;
mod errors;
mod helpers;
mod types;

use soroban_sdk::{contract, contractimpl, Address, Env};

use errors::AuctionError;
use types::AuctionState;

pub use errors::AuctionError as Error;

#[contract]
pub struct AuctionContract;

#[contractimpl]
impl AuctionContract {
    /// Create a new auction.
    ///
    /// # Arguments
    /// - `seller`   — address that receives the winning bid (must sign)
    /// - `token`    — SEP-41 token contract address used for bidding
    /// - `min_bid`  — minimum acceptable bid (in token's smallest unit)
    /// - `deadline` — Unix timestamp (seconds) after which the auction ends
    pub fn create_auction(
        env: Env,
        seller: Address,
        token: Address,
        min_bid: i128,
        deadline: u64,
    ) -> Result<(), AuctionError> {
        auction::create(&env, seller, token, min_bid, deadline)
    }

    /// Place a bid. Automatically refunds the previous highest bidder.
    ///
    /// # Arguments
    /// - `bidder` — address placing the bid (must sign)
    /// - `amount` — bid amount; must exceed both `min_bid` and current `highest_bid`
    pub fn place_bid(env: Env, bidder: Address, amount: i128) -> Result<(), AuctionError> {
        bid::place(&env, bidder, amount)
    }

    /// Finalize the auction after its deadline.
    ///
    /// Anyone may call this. Transfers the highest bid to the seller.
    /// If there were no bids, the auction closes cleanly with no transfers.
    pub fn finalize_auction(env: Env) -> Result<(), AuctionError> {
        auction::finalize(&env)
    }

    /// Cancel the auction. Only the seller can cancel, and only before any bids.
    ///
    /// # Arguments
    /// - `caller` — must be the seller address (must sign)
    pub fn cancel_auction(env: Env, caller: Address) -> Result<(), AuctionError> {
        auction::cancel(&env, caller)
    }

    /// Read the current auction state.
    pub fn get_auction(env: Env) -> Result<AuctionState, AuctionError> {
        helpers::load_auction(&env)
    }
}

#[cfg(test)]
mod test;
