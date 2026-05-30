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
no-loss-auction-protocol/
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

## Testing

The project has two levels of testing: **unit/integration tests** (Rust, no network) and **end-to-end tests** (live testnet via CLI or browser).

---

### Level 1 — Unit & Integration Tests (Rust)

These run entirely in-memory using Soroban's test environment. No network, no wallet, no tokens needed.

```bash
cd no-loss-auction
cargo test
```

All 18 tests cover every function and every error path:

| Test | What it verifies |
|---|---|
| `test_create_auction_success` | Auction is created and state is correct |
| `test_create_auction_already_exists_fails` | Cannot create a second auction |
| `test_create_auction_deadline_in_past_fails` | Deadline must be in the future |
| `test_get_auction_not_found` | Returns error when no auction exists |
| `test_get_auction_returns_state` | State is readable after creation |
| `test_place_first_bid_success` | First bid is accepted and recorded |
| `test_place_bid_below_min_bid_fails` | Bids below minimum are rejected |
| `test_place_bid_not_higher_than_current_fails` | Bids must strictly exceed current highest |
| `test_outbid_refunds_previous_bidder` | **No-loss guarantee** — previous bidder is refunded |
| `test_place_bid_after_deadline_fails` | Bids after deadline are rejected |
| `test_place_bid_on_cancelled_auction_fails` | Cannot bid on a cancelled auction |
| `test_finalize_auction_with_bids_success` | Winning bid is transferred to seller |
| `test_finalize_auction_no_bids_success` | Finalizes cleanly when no bids placed |
| `test_finalize_before_deadline_fails` | Cannot finalize before deadline |
| `test_finalize_already_finalized_fails` | Cannot finalize twice |
| `test_cancel_auction_no_bids_success` | Seller can cancel with no bids |
| `test_cancel_auction_with_bids_fails` | Cannot cancel after bids placed |
| `test_cancel_auction_unauthorized_fails` | Only seller can cancel |

---

### Level 2 — Live Testnet Testing (CLI)

Test the deployed contract directly from the terminal — no browser required.

#### Step 1 — Deploy a test token

Use the native XLM wrapped as a SEP-41 token (Stellar Asset Contract):

```bash
stellar contract asset deploy --asset native --source sam --network testnet
```

Save the contract ID printed — this is your **TOKEN_ADDRESS**.

#### Step 2 — Get a deadline 10 minutes from now

```bash
date -d "+10 minutes" +%s
```

Save the printed number — this is your **DEADLINE**.

#### Step 3 — Create an auction

```bash
stellar contract invoke \
  --id CDR33SFHFTYW3STELA7PUF5YF4TW4RZZLMZKAE6ABQISQCF6MFKPK7OK \
  --source sam \
  --network testnet \
  -- create_auction \
  --seller $(stellar keys address sam) \
  --token TOKEN_ADDRESS \
  --min_bid 100 \
  --deadline DEADLINE
```

#### Step 4 — Read auction state

```bash
stellar contract invoke \
  --id CDR33SFHFTYW3STELA7PUF5YF4TW4RZZLMZKAE6ABQISQCF6MFKPK7OK \
  --source sam \
  --network testnet \
  -- get_auction
```

Expected: JSON object with `seller`, `token`, `min_bid`, `highest_bid: 0`, `highest_bidder: null`, `finalized: false`, `cancelled: false`.

#### Step 5 — Place a bid

```bash
stellar contract invoke \
  --id CDR33SFHFTYW3STELA7PUF5YF4TW4RZZLMZKAE6ABQISQCF6MFKPK7OK \
  --source sam \
  --network testnet \
  -- place_bid \
  --bidder $(stellar keys address sam) \
  --amount 200
```

#### Step 6 — Finalize (after deadline)

```bash
stellar contract invoke \
  --id CDR33SFHFTYW3STELA7PUF5YF4TW4RZZLMZKAE6ABQISQCF6MFKPK7OK \
  --source sam \
  --network testnet \
  -- finalize_auction
```

---

### Level 3 — Frontend End-to-End Testing (Browser)

Tests the full stack: browser → Freighter wallet → Soroban RPC → contract.

#### Prerequisites
- [Freighter](https://www.freighter.app/) browser extension installed
- Freighter switched to **Testnet**
- At least two testnet accounts (Account A = seller/bidder, Account B = second bidder)
- Both accounts funded via [Stellar Friendbot](https://friendbot.stellar.org)

#### Start the frontend

```bash
cd frontend
npx http-server . -p 3000
```

Open `http://localhost:3000`.

#### Test flow

| Step | Action | Expected result |
|---|---|---|
| 1 | Click **Connect Freighter** | Wallet address appears in header |
| 2 | Click **Refresh** | "No auction exists yet" message |
| 3 | Fill Create Auction form and submit | Freighter popup → approve → auction state appears after refresh |
| 4 | Enter bid amount `200`, click **Place Bid** | Freighter popup → approve → highest bid updates to `200` |
| 5 | Switch Freighter to Account B, bid `500` | Account A is auto-refunded; highest bid updates to `500` |
| 6 | Switch back to Account A, check balance | Balance fully restored (no-loss guarantee confirmed) |
| 7 | Wait for deadline, click **Finalize Auction** | Status changes to `Finalized`; seller receives `500` tokens |
| 8 | Try **Place Bid** on finalized auction | Activity log shows `AlreadyFinalized` error |
| 9 | Try **Cancel Auction** on finalized auction | Activity log shows `AlreadyFinalized` error |

#### Verify on-chain

Every transaction can be verified on Stellar Expert:

```
https://stellar.expert/explorer/testnet/contract/CDR33SFHFTYW3STELA7PUF5YF4TW4RZZLMZKAE6ABQISQCF6MFKPK7OK
```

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
