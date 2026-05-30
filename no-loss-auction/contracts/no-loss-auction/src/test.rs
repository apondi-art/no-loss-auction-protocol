#![cfg(test)]

extern crate std;

use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{Client as TokenClient, StellarAssetClient},
    Address, Env,
};

use super::{AuctionContract, AuctionContractClient};
use crate::errors::AuctionError;

// ── Test helpers ─────────────────────────────────────────────────────────────

/// Raw values returned by setup.
/// Clients are created inline per test to avoid self-referential struct lifetimes.
struct TestSetup {
    env: Env,
    contract_id: Address,
    token: Address,
    seller: Address,
    bidder_a: Address,
    bidder_b: Address,
}

/// Build the test environment: deploy contracts, fund bidders, pin ledger time.
fn setup() -> TestSetup {
    let env = Env::default();
    env.mock_all_auths(); // auto-approve all auth checks in tests

    let contract_id = env.register(AuctionContract, ());

    // Deploy a test SEP-41 token (Stellar Asset Contract)
    let admin = Address::generate(&env);
    let token_contract = env.register_stellar_asset_contract_v2(admin.clone());
    let token = token_contract.address();
    let token_admin = StellarAssetClient::new(&env, &token);

    let seller = Address::generate(&env);
    let bidder_a = Address::generate(&env);
    let bidder_b = Address::generate(&env);

    // Fund bidders with 10_000 tokens each
    token_admin.mint(&bidder_a, &10_000);
    token_admin.mint(&bidder_b, &10_000);

    // Pin current time so deadline math is predictable across all tests
    env.ledger().with_mut(|l| l.timestamp = 1_000);

    TestSetup { env, contract_id, token, seller, bidder_a, bidder_b }
}

/// Helper: extract the AuctionError from a try_* result.
///
/// In Soroban SDK v25, `try_*` returns `Result<T, Result<E, InvokeError>>`.
/// Contract errors come back as `Err(Ok(AuctionError))`.
/// `.unwrap_err()` gives `Result<AuctionError, InvokeError>`.
/// `.unwrap()` on that gives `AuctionError`.
fn get_contract_err<T: core::fmt::Debug>(result: Result<T, Result<AuctionError, impl core::fmt::Debug>>) -> AuctionError {
    result.unwrap_err().unwrap()
}

/// Convenience: create a default auction with min_bid=100, deadline=1_500.
fn create_default_auction(client: &AuctionContractClient, s: &TestSetup) {
    client.create_auction(&s.seller, &s.token, &100, &1_500);
}

/// Move ledger past the auction deadline.
fn advance_past_deadline(s: &TestSetup) {
    s.env.ledger().with_mut(|l| l.timestamp = 2_000);
}

// ── create_auction ────────────────────────────────────────────────────────────

#[test]
fn test_create_auction_success() {
    let s = setup();
    let client = AuctionContractClient::new(&s.env, &s.contract_id);

    client.create_auction(&s.seller, &s.token, &100, &1_500);

    let auction = client.get_auction();
    assert_eq!(auction.seller, s.seller);
    assert_eq!(auction.token, s.token);
    assert_eq!(auction.min_bid, 100);
    assert_eq!(auction.deadline, 1_500);
    assert_eq!(auction.highest_bid, 0);
    assert!(auction.highest_bidder.is_none());
    assert!(!auction.finalized);
    assert!(!auction.cancelled);
}

#[test]
fn test_create_auction_already_exists_fails() {
    let s = setup();
    let client = AuctionContractClient::new(&s.env, &s.contract_id);
    create_default_auction(&client, &s);

    let err = get_contract_err(client.try_create_auction(&s.seller, &s.token, &100, &1_500));
    assert_eq!(err, AuctionError::AlreadyExists);
}

#[test]
fn test_create_auction_deadline_in_past_fails() {
    let s = setup();
    let client = AuctionContractClient::new(&s.env, &s.contract_id);
    // current time = 1_000, deadline = 500 → in the past
    let err = get_contract_err(client.try_create_auction(&s.seller, &s.token, &100, &500));
    assert_eq!(err, AuctionError::DeadlineInPast);
}

// ── get_auction ───────────────────────────────────────────────────────────────

#[test]
fn test_get_auction_not_found() {
    let s = setup();
    let client = AuctionContractClient::new(&s.env, &s.contract_id);

    let err = get_contract_err(client.try_get_auction());
    assert_eq!(err, AuctionError::NotFound);
}

#[test]
fn test_get_auction_returns_state() {
    let s = setup();
    let client = AuctionContractClient::new(&s.env, &s.contract_id);
    create_default_auction(&client, &s);

    let auction = client.get_auction();
    assert_eq!(auction.min_bid, 100);
    assert_eq!(auction.deadline, 1_500);
}

// ── place_bid ─────────────────────────────────────────────────────────────────

#[test]
fn test_place_first_bid_success() {
    let s = setup();
    let client = AuctionContractClient::new(&s.env, &s.contract_id);
    create_default_auction(&client, &s);

    client.place_bid(&s.bidder_a, &200);

    let auction = client.get_auction();
    assert_eq!(auction.highest_bid, 200);
    assert_eq!(auction.highest_bidder, Some(s.bidder_a.clone()));
}

#[test]
fn test_place_bid_below_min_bid_fails() {
    let s = setup();
    let client = AuctionContractClient::new(&s.env, &s.contract_id);
    create_default_auction(&client, &s); // min_bid = 100

    let err = get_contract_err(client.try_place_bid(&s.bidder_a, &50));
    assert_eq!(err, AuctionError::BidTooLow);
}

#[test]
fn test_place_bid_not_higher_than_current_fails() {
    let s = setup();
    let client = AuctionContractClient::new(&s.env, &s.contract_id);
    create_default_auction(&client, &s);
    client.place_bid(&s.bidder_a, &200);

    // Equal to current highest — must be strictly greater
    let err = get_contract_err(client.try_place_bid(&s.bidder_b, &200));
    assert_eq!(err, AuctionError::BidTooLow);
}

#[test]
fn test_outbid_refunds_previous_bidder() {
    let s = setup();
    let client = AuctionContractClient::new(&s.env, &s.contract_id);
    let token_client = TokenClient::new(&s.env, &s.token);
    create_default_auction(&client, &s);

    // bidder_a bids 200 — tokens leave their wallet
    client.place_bid(&s.bidder_a, &200);
    assert_eq!(token_client.balance(&s.bidder_a), 10_000 - 200);

    // bidder_b outbids with 500 — bidder_a must be refunded automatically (no-loss)
    client.place_bid(&s.bidder_b, &500);
    assert_eq!(token_client.balance(&s.bidder_a), 10_000); // fully restored

    let auction = client.get_auction();
    assert_eq!(auction.highest_bid, 500);
    assert_eq!(auction.highest_bidder, Some(s.bidder_b.clone()));
}

#[test]
fn test_place_bid_after_deadline_fails() {
    let s = setup();
    let client = AuctionContractClient::new(&s.env, &s.contract_id);
    create_default_auction(&client, &s);
    advance_past_deadline(&s);

    let err = get_contract_err(client.try_place_bid(&s.bidder_a, &200));
    assert_eq!(err, AuctionError::AuctionEnded);
}

#[test]
fn test_place_bid_on_cancelled_auction_fails() {
    let s = setup();
    let client = AuctionContractClient::new(&s.env, &s.contract_id);
    create_default_auction(&client, &s);
    client.cancel_auction(&s.seller);

    let err = get_contract_err(client.try_place_bid(&s.bidder_a, &200));
    assert_eq!(err, AuctionError::AlreadyCancelled);
}

// ── finalize_auction ──────────────────────────────────────────────────────────

#[test]
fn test_finalize_auction_with_bids_success() {
    let s = setup();
    let client = AuctionContractClient::new(&s.env, &s.contract_id);
    let token_client = TokenClient::new(&s.env, &s.token);
    create_default_auction(&client, &s);

    client.place_bid(&s.bidder_a, &300);
    advance_past_deadline(&s);

    let seller_before = token_client.balance(&s.seller);
    client.finalize_auction();
    let seller_after = token_client.balance(&s.seller);

    // Seller receives exactly the winning bid
    assert_eq!(seller_after - seller_before, 300);
    assert!(client.get_auction().finalized);
}

#[test]
fn test_finalize_auction_no_bids_success() {
    let s = setup();
    let client = AuctionContractClient::new(&s.env, &s.contract_id);
    create_default_auction(&client, &s);
    advance_past_deadline(&s);

    // No bids — should finalize cleanly with no token transfers
    client.finalize_auction();
    assert!(client.get_auction().finalized);
}

#[test]
fn test_finalize_before_deadline_fails() {
    let s = setup();
    let client = AuctionContractClient::new(&s.env, &s.contract_id);
    create_default_auction(&client, &s);
    // Do NOT advance past deadline

    let err = get_contract_err(client.try_finalize_auction());
    assert_eq!(err, AuctionError::AuctionNotEnded);
}

#[test]
fn test_finalize_already_finalized_fails() {
    let s = setup();
    let client = AuctionContractClient::new(&s.env, &s.contract_id);
    create_default_auction(&client, &s);
    advance_past_deadline(&s);
    client.finalize_auction();

    let err = get_contract_err(client.try_finalize_auction());
    assert_eq!(err, AuctionError::AlreadyFinalized);
}

// ── cancel_auction ────────────────────────────────────────────────────────────

#[test]
fn test_cancel_auction_no_bids_success() {
    let s = setup();
    let client = AuctionContractClient::new(&s.env, &s.contract_id);
    create_default_auction(&client, &s);

    client.cancel_auction(&s.seller);
    assert!(client.get_auction().cancelled);
}

#[test]
fn test_cancel_auction_with_bids_fails() {
    let s = setup();
    let client = AuctionContractClient::new(&s.env, &s.contract_id);
    create_default_auction(&client, &s);
    client.place_bid(&s.bidder_a, &200);

    let err = get_contract_err(client.try_cancel_auction(&s.seller));
    assert_eq!(err, AuctionError::HasBids);
}

#[test]
fn test_cancel_auction_unauthorized_fails() {
    let s = setup();
    let client = AuctionContractClient::new(&s.env, &s.contract_id);
    create_default_auction(&client, &s);

    // bidder_a is not the seller
    let err = get_contract_err(client.try_cancel_auction(&s.bidder_a));
    assert_eq!(err, AuctionError::Unauthorized);
}
