/**
 * Perpetua Stream contract error code to human-readable message parser.
 *
 * Maps raw Soroban contract error discriminants (integers) to stable,
 * actionable messages.  Error codes are the `#[repr(u32)]` discriminants
 * from `contracts/stream/src/error.rs` and are part of the public ABI.
 *
 * @module errors
 */

/**
 * Numeric discriminants assigned to the stream contract's public errors.
 * The values are ABI data; keep this union aligned with `stream/src/error.rs`.
 */
export type StreamErrorCode =
  | 1  // StreamNotFound
  | 2  // InvalidTimeRange
  | 3  // InvalidCliff
  | 4  // InvalidDeposit
  | 5  // DepositRateTooLow
  | 6  // SelfStream
  | 7  // Unauthorized
  | 8  // NotCancellable
  | 9  // NotPausable
  | 10 // NotTransferable
  | 11 // StreamNotActive
  | 12 // StreamNotPaused
  | 13 // StreamAlreadyPaused
  | 14 // StreamTerminated
  | 15 // StreamMatured
  | 16 // InsufficientWithdrawable
  | 17 // NothingToWithdraw
  | 18 // InvalidAmount
  | 19 // BatchTooLarge
  | 20 // EmptyBatch
  | 21 // DuplicateStreamId
  | 22 // Overflow
  | 23 // TopUpTooSmall
  | 24 // StreamIdExhausted
  | 25 // TokenTransferFailed
  | 26 // TokenMissing
  | 27 // DelegateNotPermitted
  | 28 // DelegateExpired
  | 29 // MalformedStreamId
  | 30 // RepeatedTransfer
  | 31 // InvalidTopUp
  | 32 // DepositTooSmall
  | 33 // StreamIdOverflow
  | 34; // BatchSizeExceeded

/** Mapping from error discriminant to human-readable message. */
const ERROR_MESSAGES: Readonly<Record<number, string>> = Object.freeze({
  1:  "StreamNotFound: no stream exists with the given id.",
  2:  "InvalidTimeRange: end_time must be greater than start_time.",
  3:  "InvalidCliff: cliff_time must be within [start_time, end_time].",
  4:  "InvalidDeposit: deposit must be a positive amount.",
  5:  "DepositRateTooLow: deposit is smaller than the stream duration in seconds.",
  6:  "SelfStream: sender and recipient cannot be the same address.",
  7:  "Unauthorized: caller is not authorized for this action.",
  8:  "NotCancellable: stream was created with cancellable=false.",
  9:  "NotPausable: stream was created with pausable=false.",
  10: "NotTransferable: stream was created with transferable=false.",
  11: "StreamNotActive: action requires an Active stream.",
  12: "StreamNotPaused: stream is not currently paused.",
  13: "StreamAlreadyPaused: stream is already paused.",
  14: "StreamTerminated: stream is cancelled or depleted.",
  15: "StreamMatured: stream accrual clock has reached end_time.",
  16: "InsufficientWithdrawable: requested amount exceeds withdrawable balance.",
  17: "NothingToWithdraw: stream has no currently withdrawable funds.",
  18: "InvalidAmount: amount must be a positive integer.",
  19: "BatchTooLarge: batch size exceeds the maximum allowed.",
  20: "EmptyBatch: no stream ids were provided.",
  21: "DuplicateStreamId: the same stream id appears more than once.",
  22: "Overflow: a checked arithmetic operation overflowed.",
  23: "TopUpTooSmall: top_up amount is too small to extend the schedule.",
  24: "StreamIdExhausted: no further stream ids can be issued.",
  25: "TokenTransferFailed: the token contract rejected the transfer.",
  26: "TokenMissing: the token address has no deployed contract.",
  27: "DelegateNotPermitted: delegate grant does not cover this operation.",
  28: "DelegateExpired: delegate grant has passed its expiry timestamp.",
  29: "MalformedStreamId: a batch element is not a valid stream id.",
  30: "RepeatedTransfer: transfer recipient is the same as the current recipient.",
  31: "InvalidTopUp: top_up amount must be a positive integer.",
  32: "DepositTooSmall: deposit is smaller than the stream duration in seconds.",
  33: "StreamIdOverflow: the next stream id would overflow u64.",
  34: "BatchSizeExceeded: batch size exceeds the maximum allowed.",
});

/**
 * Highest known stream error discriminant.
 *
 * The known error table is dense over the inclusive range `1..=34`; values
 * outside that range are not recognized by {@link isKnownStreamError}.
 */
export const MAX_STREAM_ERROR_CODE = 34;

/**
 * Maximum diagnostic string length scanned by {@link decodeContractError}.
 *
 * JavaScript's `string.length` is used, so this limit is UTF-16 code units,
 * not encoded bytes. Longer input is rejected without scanning.
 */
export const MAX_DIAGNOSTIC_LEN = 512;

/**
 * Parse a raw Perpetua stream contract error code into a human-readable
 * message.
 *
 * When a Soroban transaction fails the RPC returns `Error(Contract, #N)`.
 * This helper maps `N` to a stable string like `StreamIsPaused` so frontend
 * applications can display meaningful messages without hardcoding the ABI
 * table. The code is only a display/diagnostic value; it does not authenticate
 * the RPC response or establish that a failed operation was authorized.
 *
 * @param errorCode - Numeric discriminant from an RPC/CLI error. Only integer
 *   values in the known range have a mapped message; all other numbers are
 *   returned as unknown.
 * @returns The mapped message, or an `Unknown stream error` fallback. This
 *   function does not throw for unknown or non-integer numeric values.
 *
 * @example
 * ```typescript
 * parseStreamError(14); // "StreamTerminated: stream is cancelled or depleted."
 * parseStreamError(99); // "Unknown stream error (code 99)."
 * ```
 */
export function parseStreamError(errorCode: number): string {
  if (isKnownStreamError(errorCode)) {
    return ERROR_MESSAGES[errorCode];
  }
  return `Unknown stream error (code ${errorCode}).`;
}

/**
 * Check whether an error code is a known Perpetua stream error.
 *
 * @param errorCode - Candidate numeric discriminant; only integers from
 *   `1` through {@link MAX_STREAM_ERROR_CODE}, inclusive, are accepted.
 * @returns `true` when the candidate maps to a known stream error; otherwise
 *   `false`. No network access or authorization check is performed.
 */
export function isKnownStreamError(errorCode: number): boolean {
  return Number.isInteger(errorCode) && errorCode >= 1 && errorCode <= MAX_STREAM_ERROR_CODE;
}

/**
 * Extract the contract error discriminant from an RPC/CLI diagnostic string of
 * the form `Error(Contract, #N)`.
 *
 * The input is treated as untrusted diagnostic text and must be no longer than
 * {@link MAX_DIAGNOSTIC_LEN} UTF-16 code units. This only extracts a number; it
 * does not verify the source, validate that the number is known, or determine
 * whether a caller was authorized.
 *
 * @param diagnostic - RPC/CLI diagnostic expected to contain
 *   `Error(Contract, #N)`, where `N` has one to ten decimal digits.
 * @returns The extracted numeric discriminant (which may be unknown), or
 *   `null` for an overlong/non-string input or text without that pattern.
 */
export function decodeContractError(diagnostic: string): number | null {
  if (typeof diagnostic !== "string" || diagnostic.length > MAX_DIAGNOSTIC_LEN) {
    return null;
  }
  const m = /Error\(Contract, #(\d{1,10})\)/.exec(diagnostic);
  return m ? Number(m[1]) : null;
}

/**
 * Extract a contract code from a diagnostic and map it to its display message.
 *
 * @param diagnostic - Untrusted RPC/CLI text subject to
 *   {@link MAX_DIAGNOSTIC_LEN}.
 * @returns The mapped or unknown-code message, or `Not a contract error.` when
 *   no code can be extracted. This is diagnostic text, not an authorization
 *   decision.
 */
export function describeContractError(diagnostic: string): string {
  const code = decodeContractError(diagnostic);
  return code === null ? "Not a contract error." : parseStreamError(code);
}

/**
 * Return the frozen mapping from known discriminants to stable messages.
 *
 * @returns A read-only view of the complete known error table.
 */
export function streamErrorTable(): Readonly<Record<number, string>> {
  return ERROR_MESSAGES;
}

/** Recovery action an operator or SDK caller should take for a failure. */
export type RecoveryAction = "none" | "restore_footprint" | "retry" | "wait_for_ledger" | "escalate";

/** Recovery classification and explanatory message returned by diagnoseFailure. */
export interface FailureDiagnosis {
  /** Suggested next action; it is guidance, not an automatic retry decision. */
  action: RecoveryAction;
  /** Human-readable description suitable for logs or an operator interface. */
  message: string;
}

/**
 * Detect a Soroban archived-entry failure from a simulation/RPC error string.
 * Archived persistent entries require a RestoreFootprint transaction before
 * the original invocation can be retried.
 */
export function isArchivedEntryError(message: string): boolean {
  return /archived|entry (?:is )?expired|restore.?footprint|ledger entry.*(?:expired|archived)/i.test(message);
}

/** Transient RPC / submission statuses that are safe to retry idempotently. */
export function isRetryableFailure(message: string): boolean {
  return /TRY_AGAIN_LATER|timeout|timed out|ETIMEDOUT|ECONNRESET|503|504|txBadSeq/i.test(message);
}

/**
 * RPC read skew: the RPC node's latest ledger lags the ledger the caller has
 * already observed. Reads from such a node must not be trusted.
 *
 * @throws RangeError on non-integer or negative ledger sequences.
 */
export function isLedgerSkewed(
  rpcLatestLedger: number,
  observedLedger: number,
  toleranceLedgers = 0,
): boolean {
  for (const v of [rpcLatestLedger, observedLedger, toleranceLedgers]) {
    if (!Number.isSafeInteger(v) || v < 0) {
      throw new RangeError(`invalid ledger value: ${v}`);
    }
  }
  return rpcLatestLedger + toleranceLedgers < observedLedger;
}

/**
 * Classify a failure into a deterministic recovery action.
 * Order matters: contract errors are never retried, archival precedes retry.
 */
export function diagnoseFailure(input: { contractErrorCode?: number; message?: string }): FailureDiagnosis {
  const { contractErrorCode, message = "" } = input;
  if (contractErrorCode !== undefined) {
    return { action: "escalate", message: parseStreamError(contractErrorCode) };
  }
  if (isArchivedEntryError(message)) {
    return { action: "restore_footprint", message: "Archived entry: submit RestoreFootprint, then retry the original invocation." };
  }
  if (isRetryableFailure(message)) {
    return { action: "retry", message: "Transient failure: retry with the same idempotency key." };
  }
  return { action: message ? "escalate" : "none", message: message || "No failure." };
}

/**
 * Deterministic idempotency key for retrying an invocation. The same
 * (contract, method, args) always yields the same key so a retry after a
 * timeout can first check whether the original transaction landed.
 */
export function retryKey(contractId: string, method: string, args: readonly (string | number | bigint)[]): string {
  return [contractId, method, ...args.map((a) => String(a))].join("|");
}
