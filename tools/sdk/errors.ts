/**
 * Perpetua Stream contract error code to human-readable message parser.
 *
 * Maps raw Soroban contract error discriminants (integers) to stable,
 * actionable messages.  Error codes are the `#[repr(u32)]` discriminants
 * from `contracts/stream/src/error.rs` and are part of the public ABI.
 *
 * @module errors
 */

/** Human-readable message for a known Perpetua stream error code. */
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

/** Highest known discriminant; the table is dense over `1..=MAX_STREAM_ERROR_CODE`. */
export const MAX_STREAM_ERROR_CODE = 34;

/** Upper bound on the input length `decodeContractError` will scan (bytes). */
export const MAX_DIAGNOSTIC_LEN = 512;

/**
 * Dense, pre-allocated lookup table indexed by discriminant (index 0 unused).
 * Using an array instead of a plain object avoids prototype-chain lookups and
 * keeps the hot path allocation-free.
 */
const ERROR_MESSAGES: ReadonlyArray<string> = Object.freeze([
  "", // 0 (unused)
  "StreamNotFound: no stream exists with the given id.",
  "InvalidTimeRange: end_time must be greater than start_time.",
  "InvalidCliff: cliff_time must be within [start_time, end_time].",
  "InvalidDeposit: deposit must be a positive amount.",
  "DepositRateTooLow: deposit is smaller than the stream duration in seconds.",
  "SelfStream: sender and recipient cannot be the same address.",
  "Unauthorized: caller is not authorized for this action.",
  "NotCancellable: stream was created with cancellable=false.",
  "NotPausable: stream was created with pausable=false.",
  "NotTransferable: stream was created with transferable=false.",
  "StreamNotActive: action requires an Active stream.",
  "StreamNotPaused: stream is not currently paused.",
  "StreamAlreadyPaused: stream is already paused.",
  "StreamTerminated: stream is cancelled or depleted.",
  "StreamMatured: stream accrual clock has reached end_time.",
  "InsufficientWithdrawable: requested amount exceeds withdrawable balance.",
  "NothingToWithdraw: stream has no currently withdrawable funds.",
  "InvalidAmount: amount must be a positive integer.",
  "BatchTooLarge: batch size exceeds the maximum allowed.",
  "EmptyBatch: no stream ids were provided.",
  "DuplicateStreamId: the same stream id appears more than once.",
  "Overflow: a checked arithmetic operation overflowed.",
  "TopUpTooSmall: top_up amount is too small to extend the schedule.",
  "StreamIdExhausted: no further stream ids can be issued.",
  "TokenTransferFailed: the token contract rejected the transfer.",
  "TokenMissing: the token address has no deployed contract.",
  "DelegateNotPermitted: delegate grant does not cover this operation.",
  "DelegateExpired: delegate grant has passed its expiry timestamp.",
  "MalformedStreamId: a batch element is not a valid stream id.",
  "RepeatedTransfer: transfer recipient is the same as the current recipient.",
  "InvalidTopUp: top_up amount must be a positive integer.",
  "DepositTooSmall: deposit is smaller than the stream duration in seconds.",
  "StreamIdOverflow: the next stream id would overflow u64.",
  "BatchSizeExceeded: batch size exceeds the maximum allowed.",
]);

/**
 * Parse a raw Perpetua stream contract error code into a human-readable
 * message.
 *
 * When a Soroban transaction fails the RPC returns `Error(Contract, #N)`.
 * This helper maps `N` to a stable string like `StreamIsPaused` so frontend
 * applications can display meaningful messages without hardcoding the ABI
 * table.
 *
 * @param errorCode - Raw integer error discriminant from the RPC response.
 * @returns Human-readable error description, or a fallback for unknown codes.
 *
 * @example
 * ```typescript
 * parseStreamError(14); // "StreamTerminated: stream is cancelled or depleted."
 * parseStreamError(99); // "Unknown stream error (code 99)."
 * ```
 */
export function parseStreamError(errorCode: number): string {
  // Single bounds check + direct array index; avoids the redundant
  // isKnownStreamError() call and object property lookup.
  if (Number.isInteger(errorCode) && errorCode >= 1 && errorCode <= MAX_STREAM_ERROR_CODE) {
    return ERROR_MESSAGES[errorCode];
  }
  return `Unknown stream error (code ${errorCode}).`;
}

/**
 * Check whether an error code is a known Perpetua stream error.
 *
 * @param errorCode - Raw integer error discriminant.
 * @returns `true` if the code is in the Perpetua stream error table.
 */
export function isKnownStreamError(errorCode: number): boolean {
  return Number.isInteger(errorCode) && errorCode >= 1 && errorCode <= MAX_STREAM_ERROR_CODE;
}

/**
 * Extract the contract error discriminant from an RPC/CLI diagnostic string of
 * the form `Error(Contract, #N)`.
 *
 * Allocation-free beyond the single regex match; inputs longer than
 * `MAX_DIAGNOSTIC_LEN` are rejected so batch payroll runs stay bounded.
 *
 * @returns the discriminant, or `null` if the text carries no contract error.
 */
export function decodeContractError(diagnostic: string): number | null {
  if (typeof diagnostic !== "string" || diagnostic.length === 0 || diagnostic.length > MAX_DIAGNOSTIC_LEN) {
    return null;
  }
  const m = /Error\(Contract, #(\d{1,10})\)/.exec(diagnostic);
  return m ? Number(m[1]) : null;
}

/** Decode a diagnostic string straight to a human-readable message. */
export function describeContractError(diagnostic: string): string {
  const code = decodeContractError(diagnostic);
  return code === null ? "Not a contract error." : parseStreamError(code);
}

/** Frozen snapshot of the code -> message table, for parity checks. */
export function streamErrorTable(): Readonly<Record<number, string>> {
  return ERROR_MESSAGES as unknown as Readonly<Record<number, string>>;
}

/** Recovery action an operator or SDK caller should take for a failure. */
export type RecoveryAction = "none" | "restore_footprint" | "retry" | "wait_for_ledger" | "escalate";

export interface FailureDiagnosis {
  action: RecoveryAction;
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

/**
 * Stable, deterministic error codes for input-boundary validation performed
 * by the generated event decoders (`tools/sdk/generated/perpetua-events.ts`).
 *
 * These codes are part of the SDK's public surface: callers can branch on
 * `PerpetuaEventValidationError.code` without parsing message text.
 */
export type EventValidationErrorCode =
  | "EMPTY_IDENTIFIER"
  | "MALFORMED_PAYLOAD"
  | "OUT_OF_RANGE_QUANTITY"
  | "OVERSIZED_PAYLOAD"
  | "DUPLICATE_ENTRY";

/** Mapping from validation error code to a stable, descriptive message. */
const EVENT_VALIDATION_MESSAGES: Readonly<Record<EventValidationErrorCode, string>> = Object.freeze({
  EMPTY_IDENTIFIER: "Empty identifier: a required identifier argument was empty or blank.",
  MALFORMED_PAYLOAD: "Malformed payload: the supplied payload is not a valid event payload.",
  OUT_OF_RANGE_QUANTITY: "Out-of-range quantity: a numeric quantity was zero, negative, or outside its allowed range.",
  OVERSIZED_PAYLOAD: "Oversized payload: the supplied payload exceeds the maximum allowed length.",
  DUPLICATE_ENTRY: "Duplicate entry: the same entry appears more than once in the input.",
});

/** Maximum number of entries accepted in a single event payload collection. */
export const MAX_EVENT_ENTRIES = 256;

/** Maximum accepted length (in characters) of a serialized event payload. */
export const MAX_EVENT_PAYLOAD_LEN = 8192;

/**
 * Structured error thrown by event decoder boundary validation.
 *
 * Carries a deterministic `code` (see {@link EventValidationErrorCode}) plus
 * the offending `field` so callers can surface precise diagnostics.
 */
export class PerpetuaEventValidationError extends Error {
  readonly code: EventValidationErrorCode;
  readonly field: string;

  constructor(code: EventValidationErrorCode, field: string, detail?: string) {
    const base = EVENT_VALIDATION_MESSAGES[code];
    super(detail ? `${base} (field: ${field}; ${detail})` : `${base} (field: ${field})`);
    this.name = "PerpetuaEventValidationError";
    this.code = code;
    this.field = field;
  }
}

/** Human-readable message for a validation error code. */
export function parseEventValidationError(code: EventValidationErrorCode): string {
  return EVENT_VALIDATION_MESSAGES[code] ?? `Unknown event validation error (code ${code}).`;
}

/** Check whether a value is a known event validation error code. */
export function isEventValidationErrorCode(code: unknown): code is EventValidationErrorCode {
  return typeof code === "string" && Object.prototype.hasOwnProperty.call(EVENT_VALIDATION_MESSAGES, code);
}

/** Frozen snapshot of the validation code -> message table, for parity checks. */
export function eventValidationErrorTable(): Readonly<Record<EventValidationErrorCode, string>> {
  return EVENT_VALIDATION_MESSAGES;
}
