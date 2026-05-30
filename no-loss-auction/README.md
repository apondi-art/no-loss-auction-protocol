# No-Loss Auction Protocol

A decentralized auction smart contract built on **Stellar** using **Soroban** (Rust).

The key feature: when a bidder is outbid, their tokens are **automatically refunded** — no one ever loses funds.

---

## Contract ID (Testnet)

```
CDR33SFHFTYW3STELA7PUF5YF4TW4RZZLMZKAE6ABQISQCF6MFKPK7OK
```

[View on Stellar Expert](https://stellar.expert/explorer/testnet/contract/CDR33SFHFTYW3STELA7PUF5YF4TW4RZZLMZKAE6ABQISQCF6MFKPK7OK)

---

## Features

| Feature | Description |
|---|---|
| Create Auction | Seller initialises an auction with a SEP-41 token, minimum bid, and deadline |
| Place Bid | Bid using any SEP-41 token; the contract acts as escrow |
| No-Loss Guarantee | Outbid? Your full bid is automatically refunded in the same transaction |
| Finalize Auction | After the deadline, anyone can finalize — winning bid is sent to the seller |
| Cancel Auction | Seller can cancel only before any bids have been placed |
| Read State | Query the full auction state at any time (no wallet needed) |

---

## Project Structure

```
week5/
├── no-loss-auction/                    ← Soroban smart contract (Rust)
│   ├── Cargo.toml                      ← workspace config
│   ├── .gitignore
│   ├── README.md
│   └── contracts/
│       └── no-loss-auction/
│           ├── Cargo.toml
│           ├── Makefile
│           └── src/
│               ├── lib.rs              ← public entry point (thin — calls into modules)
│               ├── types.rs            ← AuctionState struct, DataKey enum, TTL constants
│               ├── errors.rs           ← AuctionError enum (10 error codes)
│               ├── helpers.rs          ← storage load/save, token transfer, current time
│               ├── auction.rs          ← create_auction / finalize_auction / cancel_auction
│               ├── bid.rs              ← place_bid + automatic refund logic
│               └── test.rs             ← 18 integration tests (all passing)
│
└── frontend/                           ← Web UI
    ├── index.html                      ← layout: wallet, auction state, action forms, log
    ├── app.js                          ← Stellar SDK + Freighter wallet integration
    ├── config.js                       ← browser-loadable config (mirrors .env)
    ├── .env                            ← environment variables (gitignored)
    └── styles.css                      ← dark-themed styling
```

---

## Smart Contract Functions

### `create_auction(seller, token, min_bid, deadline)`

Initialises a new auction. Only one auction can exist per contract instance.

| Parameter | Type | Description |
|---|---|---|
| `seller` | `Address` | Address that receives the winning bid — must sign this call |
| `token` | `Address` | SEP-41 token contract address used for bidding |
| `min_bid` | `i128` | Floor price in the token's smallest unit |
| `deadline` | `u64` | Unix timestamp (seconds) after which the auction can be finalized |

**Errors:** `AlreadyExists`, `DeadlineInPast`

---

### `place_bid(bidder, amount)`

Places a bid. Automatically refunds the previous highest bidder before accepting the new bid.

| Parameter | Type | Description |
|---|---|---|
| `bidder` | `Address` | Address placing the bid — must sign this call |
| `amount` | `i128` | Must be strictly greater than the current highest bid AND >= `min_bid` |

**Errors:** `NotFound`, `AlreadyCancelled`, `AlreadyFinalized`, `AuctionEnded`, `BidTooLow`

---

### `finalize_auction()`

Finalizes the auction after its deadline. No auth required — anyone may call this.

- If bids were placed: transfers the highest bid to the seller.
- If no bids were placed: the auction closes cleanly with no transfers.

**Errors:** `NotFound`, `AlreadyFinalized`, `AlreadyCancelled`, `AuctionNotEnded`

---

### `cancel_auction(caller)`

Cancels the auction. Only the seller can cancel, and only before any bids are placed.
This prevents a seller from cancelling after receiving a high bid.

| Parameter | Type | Description |
|---|---|---|
| `caller` | `Address` | Must be the seller — must sign this call |

**Errors:** `NotFound`, `AlreadyFinalized`, `AlreadyCancelled`, `Unauthorized`, `HasBids`

---

### `get_auction()`

Returns the full current `AuctionState`. Read-only — no wallet or auth required.

**Errors:** `NotFound`

---

## Error Reference

| Code | Name | Meaning |
|---|---|---|
| 1 | `AlreadyExists` | An auction already exists for this contract instance |
| 2 | `NotFound` | No auction has been created yet |
| 3 | `AuctionEnded` | The deadline has already passed |
| 4 | `AuctionNotEnded` | The deadline has not passed yet (used when trying to finalize early) |
| 5 | `AlreadyFinalized` | The auction has already been finalized |
| 6 | `AlreadyCancelled` | The auction has already been cancelled |
| 7 | `BidTooLow` | Bid is below `min_bid` or not strictly greater than the current highest bid |
| 8 | `HasBids` | Cannot cancel — at least one bid has been placed |
| 9 | `Unauthorized` | Caller is not the seller |
| 10 | `DeadlineInPast` | The deadline provided is already in the past |

---

## How the No-Loss Mechanism Works

```
Bidder A places bid of 200 tokens
  └─ 200 tokens:  Bidder A  ──►  Contract (escrow)

Bidder B outbids with 500 tokens
  ├─ 200 tokens:  Contract  ──►  Bidder A  (automatic refund — no-loss guarantee)
  └─ 500 tokens:  Bidder B  ──►  Contract (escrow)

Auction finalized after deadline
  └─ 500 tokens:  Contract  ──►  Seller

Final balances
  Bidder A  fully restored to original balance  ✓
  Bidder B  paid 500 tokens (winning bid)        ✓
  Seller    received 500 tokens                  ✓
```

The contract acts as a trustless escrow. At any point, it holds exactly the current highest bid and nothing more.

---

## Getting Started

### Prerequisites

| Tool | Version | Purpose |
|---|---|---|
| Rust (stable) | 1.80+ | Compile the contract |
| Stellar CLI | v26+ | Build, deploy, invoke |
| Node.js | v18+ | Serve the frontend |
| [Freighter](https://www.freighter.app/) | latest | Browser wallet for signing |

---

### 1. Clone and build

```bash
cd no-loss-auction
stellar contract build
```

Output WASM:
```
target/wasm32v1-none/release/no_loss_auction.wasm
```

---

### 2. Run tests

```bash
cargo test
```

Expected:
```
running 18 tests
test test::test_create_auction_success                  ... ok
test test::test_create_auction_already_exists_fails     ... ok
test test::test_create_auction_deadline_in_past_fails   ... ok
test test::test_get_auction_not_found                   ... ok
test test::test_get_auction_returns_state               ... ok
test test::test_place_first_bid_success                 ... ok
test test::test_place_bid_below_min_bid_fails           ... ok
test test::test_place_bid_not_higher_than_current_fails ... ok
test test::test_outbid_refunds_previous_bidder          ... ok
test test::test_place_bid_after_deadline_fails          ... ok
test test::test_place_bid_on_cancelled_auction_fails    ... ok
test test::test_finalize_auction_with_bids_success      ... ok
test test::test_finalize_auction_no_bids_success        ... ok
test test::test_finalize_before_deadline_fails          ... ok
test test::test_finalize_already_finalized_fails        ... ok
test test::test_cancel_auction_no_bids_success          ... ok
test test::test_cancel_auction_with_bids_fails          ... ok
test test::test_cancel_auction_unauthorized_fails       ... ok

test result: ok. 18 passed; 0 failed; 0 ignored
```

---

### 3. Deploy to testnet

```bash
# Fund your account (skip if already funded)
stellar keys generate --global sam --network testnet --fund

# Deploy (run as one line)
stellar contract deploy --wasm target/wasm32v1-none/release/no_loss_auction.wasm --source sam --network testnet
```

The CLI prints your contract ID on success. Copy it.

---

### 4. Configure the frontend

Open `frontend/config.js` and update both values:

```js
window.ENV = {
  CONTRACT_ID: 'YOUR_DEPLOYED_CONTRACT_ID',
  // ...
};
```

Also update `frontend/.env` to keep them in sync:

```env
CONTRACT_ID=YOUR_DEPLOYED_CONTRACT_ID
```

> `.env` is gitignored — it never gets committed.

---

### 5. Run the frontend

```bash
cd frontend
npx http-server . -p 3000
```

Open `http://localhost:3000` in your browser. Make sure Freighter is installed and switched to **Testnet**.

---

## Tech Stack

| Layer | Technology |
|---|---|
| Smart contract | Rust · Soroban SDK v25 |
| Token standard | SEP-41 |
| Blockchain | Stellar Testnet |
| Frontend | Vanilla HTML / CSS / JS |
| Wallet integration | Freighter |
| RPC | Soroban RPC Testnet |
| Build tool | Stellar CLI v26 |

---

## License

MIT
