use soroban_sdk::{contracttype, Address};

/// Represents the full state of an auction stored on-chain.
#[contracttype]
#[derive(Clone, Debug)]
pub struct AuctionState {
    /// The address that created the auction and will receive the winning bid
    pub seller: Address,
    /// SEP-41 token used for bidding
    pub token: Address,
    /// Minimum bid amount in token's smallest unit
    pub min_bid: i128,
    /// Current highest bid amount
    pub highest_bid: i128,
    /// Address of the current highest bidder (None if no bids yet)
    pub highest_bidder: Option<Address>,
    /// Unix timestamp (seconds) after which the auction can be finalized
    pub deadline: u64,
    /// True once the auction has been finalized and funds transferred to seller
    pub finalized: bool,
    /// True once the auction has been cancelled by the seller
    pub cancelled: bool,
}

/// Storage keys used in persistent storage.
#[contracttype]
pub enum DataKey {
    /// The single auction state entry
    Auction,
}

/// How many ledgers below this threshold triggers a TTL extension
pub const LEDGER_THRESHOLD: u32 = 100;

/// How many ledgers to extend TTL to when bumping
pub const LEDGER_BUMP: u32 = 500;
