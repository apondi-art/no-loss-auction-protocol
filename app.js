// ─────────────────────────────────────────────────────────────────────────────
//  No-Loss Auction — Frontend
//  All config lives in .env (reference) and config.js (browser-loadable).
//  Do NOT edit values here — edit config.js instead.
// ─────────────────────────────────────────────────────────────────────────────

const CONTRACT_ID        = window.ENV.CONTRACT_ID;
const RPC_URL            = window.ENV.RPC_URL;
const NETWORK_PASSPHRASE = window.ENV.NETWORK_PASSPHRASE;
const BASE_FEE           = '100000'; // 0.01 XLM — generous for Soroban ops

// ── Wallet ───────────────────────────────────────────────────────────────────

/**
 * Returns the connected Freighter wallet public key.
 * Supports both old (window.freighter) and new (window.freighterApi) injection.
 */
async function getPublicKey() {
  if (typeof window.freighterApi !== 'undefined') {
    const result = await window.freighterApi.requestAccess();
    if (result.error) throw new Error('Freighter: ' + result.error);
    return result.address;
  }
  if (typeof window.freighter !== 'undefined') {
    return await window.freighter.getPublicKey();
  }
  throw new Error('Freighter wallet not found. Install the Freighter browser extension.');
}

/**
 * Signs a transaction XDR string using Freighter and returns the signed XDR.
 */
async function signTransaction(xdr) {
  const opts = { networkPassphrase: NETWORK_PASSPHRASE };

  if (typeof window.freighterApi !== 'undefined') {
    const result = await window.freighterApi.signTransaction(xdr, opts);
    if (result.error) throw new Error('Freighter sign: ' + result.error);
    return result.signedTxXdr;
  }
  if (typeof window.freighter !== 'undefined') {
    return await window.freighter.signTransaction(xdr, NETWORK_PASSPHRASE);
  }
  throw new Error('Freighter wallet not found.');
}

// ── Argument Encoders ─────────────────────────────────────────────────────────

/** Encode a Stellar public key or contract address as ScVal Address. */
function encodeAddress(addressStr) {
  return StellarSdk.Address.fromString(addressStr).toScVal();
}

/** Encode a JavaScript BigInt or number as ScVal i128. */
function encodeI128(value) {
  return StellarSdk.nativeToScVal(BigInt(value), { type: 'i128' });
}

/** Encode a JavaScript number as ScVal u64. */
function encodeU64(value) {
  return StellarSdk.nativeToScVal(BigInt(value), { type: 'u64' });
}

// ── Transaction Builder ───────────────────────────────────────────────────────

/**
 * Build, simulate, sign, and submit a contract invocation.
 * Returns the final getTransaction response.
 */
async function invokeContract(methodName, args = []) {
  log('pending', `Invoking ${methodName}…`);

  const server   = new StellarSdk.SorobanRpc.Server(RPC_URL);
  const contract = new StellarSdk.Contract(CONTRACT_ID);
  const pubKey   = await getPublicKey();
  const account  = await server.getAccount(pubKey);

  // 1. Build unsigned transaction
  const tx = new StellarSdk.TransactionBuilder(account, {
    fee: BASE_FEE,
    networkPassphrase: NETWORK_PASSPHRASE,
  })
    .addOperation(contract.call(methodName, ...args))
    .setTimeout(60)
    .build();

  // 2. Simulate to get footprint + auth entries
  const simResult = await server.simulateTransaction(tx);
  if (StellarSdk.SorobanRpc.Api.isSimulationError(simResult)) {
    throw new Error('Simulation failed: ' + simResult.error);
  }

  // 3. Assemble: applies resource fees, footprint, and auth entries
  const assembled = StellarSdk.SorobanRpc.assembleTransaction(
    tx,
    simResult,
  ).build();

  // 4. Sign with Freighter
  log('pending', 'Waiting for Freighter signature…');
  const signedXdr = await signTransaction(assembled.toXDR());

  // 5. Reconstruct and submit
  const signedTx = StellarSdk.TransactionBuilder.fromXDR(
    signedXdr,
    NETWORK_PASSPHRASE,
  );
  const sendResult = await server.sendTransaction(signedTx);

  if (sendResult.status === 'ERROR') {
    const msg = sendResult.errorResult?.result()?.value()?.toString() ?? 'Unknown error';
    throw new Error('Send failed: ' + msg);
  }

  // 6. Poll until the ledger closes (max ~30 s)
  log('pending', `Submitted (hash: ${sendResult.hash.slice(0, 12)}…). Waiting for ledger…`);
  let attempt = 0;
  while (attempt < 15) {
    await sleep(2000);
    const response = await server.getTransaction(sendResult.hash);
    if (response.status === 'NOT_FOUND') { attempt++; continue; }
    if (response.status === 'FAILED')
      throw new Error('Transaction failed on-chain.');
    return response; // SUCCESS
  }
  throw new Error('Timed out waiting for transaction confirmation.');
}

/**
 * Simulate a read-only contract call and return the result ScVal.
 * No wallet required, no ledger write.
 */
async function simulateRead(methodName, args = []) {
  const server   = new StellarSdk.SorobanRpc.Server(RPC_URL);
  const contract = new StellarSdk.Contract(CONTRACT_ID);

  // Use a dummy account for simulation (doesn't need to exist on testnet)
  const dummyKeypair = StellarSdk.Keypair.random();
  const account = new StellarSdk.Account(dummyKeypair.publicKey(), '0');

  const tx = new StellarSdk.TransactionBuilder(account, {
    fee: BASE_FEE,
    networkPassphrase: NETWORK_PASSPHRASE,
  })
    .addOperation(contract.call(methodName, ...args))
    .setTimeout(30)
    .build();

  const simResult = await server.simulateTransaction(tx);
  if (StellarSdk.SorobanRpc.Api.isSimulationError(simResult)) {
    throw new Error('Simulation error: ' + simResult.error);
  }
  return simResult.result?.retval ?? null;
}

// ── Auction State Parser ──────────────────────────────────────────────────────

/**
 * Decode an AuctionState ScVal returned by get_auction into a plain JS object.
 */
function decodeAuctionState(scVal) {
  if (!scVal || scVal.switch().name !== 'scvMap') return null;

  const map = {};
  scVal.map().forEach(entry => {
    const key = entry.key().sym().toString();
    map[key] = entry.val();
  });

  const getString = (scv) => {
    switch (scv.switch().name) {
      case 'scvAddress': return StellarSdk.Address.fromScVal(scv).toString();
      case 'scvBool':    return scv.b();
      case 'scvI128':    return scv.i128().lo().toString(); // simplified
      case 'scvU64':     return scv.u64().toString();
      case 'scvVoid':    return null;
      default:           return scv.switch().name;
    }
  };

  const decodeOptAddress = (scv) => {
    if (!scv) return null;
    if (scv.switch().name === 'scvVoid') return null;
    if (scv.switch().name === 'scvAddress')
      return StellarSdk.Address.fromScVal(scv).toString();
    // Option<T> stored as enum variant
    if (scv.switch().name === 'scvVec') {
      const vec = scv.vec();
      if (!vec || vec.length === 0) return null;
      return StellarSdk.Address.fromScVal(vec[0]).toString();
    }
    return getString(scv);
  };

  return {
    seller:          getString(map['seller']),
    token:           getString(map['token']),
    min_bid:         getString(map['min_bid']),
    highest_bid:     getString(map['highest_bid']),
    highest_bidder:  decodeOptAddress(map['highest_bidder']),
    deadline:        getString(map['deadline']),
    finalized:       getString(map['finalized']),
    cancelled:       getString(map['cancelled']),
  };
}

// ── Contract Functions ────────────────────────────────────────────────────────

async function createAuction(tokenAddr, minBid, deadline) {
  const pubKey = await getPublicKey();
  await invokeContract('create_auction', [
    encodeAddress(pubKey),      // seller = connected wallet
    encodeAddress(tokenAddr),
    encodeI128(minBid),
    encodeU64(deadline),
  ]);
  log('success', 'Auction created!');
  await refreshAuctionState();
}

async function placeBid(amount) {
  const pubKey = await getPublicKey();
  await invokeContract('place_bid', [
    encodeAddress(pubKey),
    encodeI128(amount),
  ]);
  log('success', `Bid of ${amount} stroops placed! (Previous bidder auto-refunded)`);
  await refreshAuctionState();
}

async function finalizeAuction() {
  await invokeContract('finalize_auction', []);
  log('success', 'Auction finalized! Winning bid transferred to seller.');
  await refreshAuctionState();
}

async function cancelAuction() {
  const pubKey = await getPublicKey();
  await invokeContract('cancel_auction', [encodeAddress(pubKey)]);
  log('success', 'Auction cancelled.');
  await refreshAuctionState();
}

async function refreshAuctionState() {
  try {
    const scVal = await simulateRead('get_auction');
    const state = decodeAuctionState(scVal);
    renderAuctionState(state);
  } catch (err) {
    if (err.message.includes('NotFound') || err.message.includes('not found')) {
      renderAuctionState(null);
    } else {
      log('error', 'Failed to load auction: ' + err.message);
    }
  }
}

// ── UI Rendering ──────────────────────────────────────────────────────────────

function renderAuctionState(state) {
  const el = document.getElementById('auction-state');

  if (!state) {
    el.innerHTML = '<p class="muted">No auction exists yet. Create one above.</p>';
    return;
  }

  const status = state.finalized ? 'Finalized'
    : state.cancelled ? 'Cancelled'
    : 'Active';
  const badgeClass = state.finalized ? 'badge-finalized'
    : state.cancelled ? 'badge-cancelled'
    : 'badge-active';

  const deadline = state.deadline
    ? new Date(parseInt(state.deadline) * 1000).toLocaleString()
    : '—';

  el.innerHTML = `
    <table class="state-table">
      <tr><td>Status</td>
          <td><span class="badge ${badgeClass}">${status}</span></td></tr>
      <tr><td>Seller</td>
          <td>${shortAddr(state.seller)}</td></tr>
      <tr><td>Token</td>
          <td>${shortAddr(state.token)}</td></tr>
      <tr><td>Min Bid</td>
          <td>${state.min_bid} stroops</td></tr>
      <tr><td>Highest Bid</td>
          <td>${state.highest_bid > 0 ? state.highest_bid + ' stroops' : '<span class="muted">no bids yet</span>'}</td></tr>
      <tr><td>Highest Bidder</td>
          <td>${state.highest_bidder ? shortAddr(state.highest_bidder) : '<span class="muted">—</span>'}</td></tr>
      <tr><td>Deadline</td>
          <td>${deadline}</td></tr>
    </table>`;
}

function shortAddr(addr) {
  if (!addr || addr.length < 10) return addr ?? '—';
  return `<span title="${addr}">${addr.slice(0, 6)}…${addr.slice(-4)}</span>`;
}

// ── Log Helpers ───────────────────────────────────────────────────────────────

function log(level, message) {
  const out = document.getElementById('log-output');
  const time = new Date().toLocaleTimeString();
  const entry = document.createElement('div');
  entry.className = `log-entry log-${level}`;
  entry.innerHTML = `<span class="log-time">[${time}]</span>${escapeHtml(message)}`;
  out.appendChild(entry);
  out.scrollTop = out.scrollHeight;
}

function escapeHtml(str) {
  return String(str)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;');
}

function sleep(ms) {
  return new Promise(r => setTimeout(r, ms));
}

// ── Event Wiring ──────────────────────────────────────────────────────────────

document.addEventListener('DOMContentLoaded', () => {

  // ── Connect wallet ──────────────────────────────────────────────────────
  document.getElementById('btn-connect').addEventListener('click', async () => {
    try {
      const pubKey = await getPublicKey();
      document.getElementById('btn-connect').classList.add('hidden');
      document.getElementById('wallet-info').classList.remove('hidden');
      document.getElementById('wallet-address').textContent =
        pubKey.slice(0, 6) + '…' + pubKey.slice(-4);
      log('success', `Wallet connected: ${pubKey}`);
    } catch (err) {
      log('error', err.message);
    }
  });

  // ── Refresh state ───────────────────────────────────────────────────────
  document.getElementById('btn-refresh').addEventListener('click', async () => {
    log('info', 'Refreshing auction state…');
    await refreshAuctionState();
  });

  // ── Create auction ──────────────────────────────────────────────────────
  document.getElementById('form-create').addEventListener('submit', async (e) => {
    e.preventDefault();
    const token    = document.getElementById('create-token').value.trim();
    const minBid   = document.getElementById('create-min-bid').value;
    const deadline = document.getElementById('create-deadline').value;
    try {
      disableBtn('btn-create', 'Creating…');
      await createAuction(token, minBid, deadline);
    } catch (err) {
      log('error', 'Create failed: ' + err.message);
    } finally {
      enableBtn('btn-create', 'Create Auction');
    }
  });

  // ── Place bid ───────────────────────────────────────────────────────────
  document.getElementById('form-bid').addEventListener('submit', async (e) => {
    e.preventDefault();
    const amount = document.getElementById('bid-amount').value;
    try {
      disableBtn('btn-bid', 'Placing bid…');
      await placeBid(amount);
    } catch (err) {
      log('error', 'Bid failed: ' + err.message);
    } finally {
      enableBtn('btn-bid', 'Place Bid');
    }
  });

  // ── Finalize ────────────────────────────────────────────────────────────
  document.getElementById('btn-finalize').addEventListener('click', async () => {
    try {
      disableBtn('btn-finalize', 'Finalizing…');
      await finalizeAuction();
    } catch (err) {
      log('error', 'Finalize failed: ' + err.message);
    } finally {
      enableBtn('btn-finalize', 'Finalize Auction');
    }
  });

  // ── Cancel ──────────────────────────────────────────────────────────────
  document.getElementById('btn-cancel').addEventListener('click', async () => {
    if (!confirm('Cancel the auction? This cannot be undone.')) return;
    try {
      disableBtn('btn-cancel', 'Cancelling…');
      await cancelAuction();
    } catch (err) {
      log('error', 'Cancel failed: ' + err.message);
    } finally {
      enableBtn('btn-cancel', 'Cancel Auction');
    }
  });

  // ── Clear log ───────────────────────────────────────────────────────────
  document.getElementById('btn-clear-log').addEventListener('click', () => {
    document.getElementById('log-output').innerHTML = '';
  });

  // ── Deadline preview ────────────────────────────────────────────────────
  document.getElementById('create-deadline').addEventListener('input', (e) => {
    const ts = parseInt(e.target.value);
    const preview = document.getElementById('deadline-preview');
    preview.textContent = ts > 0
      ? '→ ' + new Date(ts * 1000).toLocaleString()
      : '';
  });

  // ── Auto-load state on page open ────────────────────────────────────────
  refreshAuctionState();

  log('info', 'App loaded. Connect your Freighter wallet to interact.');
  if (!CONTRACT_ID || CONTRACT_ID === 'YOUR_CONTRACT_ID_HERE') {
    log('error', 'CONTRACT_ID is not set! Open frontend/config.js and set the deployed contract ID.');
  }
});

// ── Button Helpers ────────────────────────────────────────────────────────────

function disableBtn(id, label) {
  const btn = document.getElementById(id);
  btn.disabled = true;
  btn.textContent = label;
}

function enableBtn(id, label) {
  const btn = document.getElementById(id);
  btn.disabled = false;
  btn.textContent = label;
}
