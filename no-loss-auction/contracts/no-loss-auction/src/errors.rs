use soroban_sdk::contracterror;

/// All errors the auction contract can return.
/// Each variant maps to a unique u32 code visible on-chain.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum AuctionError {
    /// An auction already exists for this contract instance
    AlreadyExists = 1,
    /// No auction has been created yet
    NotFound = 2,
    /// The auction deadline has already passed
    AuctionEnded = 3,
    /// The auction deadline has not passed yet (used when trying to finalize early)
    AuctionNotEnded = 4,
    /// The auction has already been finalized
    AlreadyFinalized = 5,
    /// The auction has already been cancelled
    AlreadyCancelled = 6,
    /// Bid amount is too low (below min_bid or not higher than current highest)
    BidTooLow = 7,
    /// Cannot cancel an auction that already has bids
    HasBids = 8,
    /// Caller is not authorized to perform this action
    Unauthorized = 9,
    /// Deadline provided is in the past
    DeadlineInPast = 10,
}
