import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { Spec } from "@stellar/stellar-sdk/contract";

/** Typed topic and data payload for the `DelegateGranted` contract event. */
export interface DelegateGrantedEvent {
  name: "DelegateGranted";
  topics: {
    stream_id: bigint | number;
    delegator: string;
    delegate: string;
  };
  data: {
    permissions: bigint | number;
    expires_at: bigint | number;
  };
}

/** Typed topic and data payload for the `DelegateRevoked` contract event. */
export interface DelegateRevokedEvent {
  name: "DelegateRevoked";
  topics: {
    stream_id: bigint | number;
    delegator: string;
    delegate: string;
  };
  data: {
    permissions: bigint | number;
  };
}

/** Typed topic and data payload for the `Cancelled` contract event. */
export interface CancelledEvent {
  name: "Cancelled";
  topics: {
    stream_id: bigint | number;
    sender: string;
    recipient: string;
  };
  data: {
    refunded: bigint | number;
    vested: bigint | number;
    withdrawn: bigint | number;
    end_time: bigint | number;
  };
}

/** Typed topic and data payload for the `Paused` contract event. */
export interface PausedEvent {
  name: "Paused";
  topics: {
    stream_id: bigint | number;
    sender: string;
  };
  data: {
    paused_at: bigint | number;
    paused_total: bigint | number;
  };
}

/** Typed topic and data payload for the `RecipientTransferred` contract event. */
export interface RecipientTransferredEvent {
  name: "RecipientTransferred";
  topics: {
    stream_id: bigint | number;
    old_recipient: string;
    new_recipient: string;
  };
  data: {
    [key: string]: unknown;
  };
}

/** Typed topic and data payload for the `Resumed` contract event. */
export interface ResumedEvent {
  name: "Resumed";
  topics: {
    stream_id: bigint | number;
    sender: string;
  };
  data: {
    paused_duration: bigint | number;
    paused_total: bigint | number;
  };
}

/** Typed topic and data payload for the `StreamCreated` contract event. */
export interface StreamCreatedEvent {
  name: "StreamCreated";
  topics: {
    stream_id: bigint | number;
    sender: string;
    recipient: string;
  };
  data: {
    token: string;
    deposited: bigint | number;
    start_time: bigint | number;
    end_time: bigint | number;
    cliff_time: bigint | number;
    cancellable: boolean;
    pausable: boolean;
    transferable: boolean;
  };
}

/** Typed topic and data payload for the `ToppedUp` contract event. */
export interface ToppedUpEvent {
  name: "ToppedUp";
  topics: {
    stream_id: bigint | number;
    sender: string;
  };
  data: {
    amount: bigint | number;
    deposited: bigint | number;
    end_time: bigint | number;
  };
}

/** Typed topic and data payload for the `TtlExtended` contract event. */
export interface TtlExtendedEvent {
  name: "TtlExtended";
  topics: {
    stream_id: bigint | number;
  };
  data: {
    extended_to_ledgers: bigint | number;
  };
}

/** Typed topic and data payload for the `Withdrawn` contract event. */
export interface WithdrawnEvent {
  name: "Withdrawn";
  topics: {
    stream_id: bigint | number;
    recipient: string;
  };
  data: {
    amount: bigint | number;
    withdrawn: bigint | number;
    deposited: bigint | number;
    status: unknown;
  };
}


const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "../../..");
const wasmCandidates = [
  path.resolve(repoRoot, "contracts/stream/target/wasm32v1-none/release/fluxora_stream.wasm"),
  path.resolve(repoRoot, "contracts/stream/target/wasm32v1-none/release/stream.wasm"),
];

/** Data value shapes accepted from Soroban RPC event responses. */
export type RpcEventValue = string | Record<string, unknown> | unknown[] | { type: string; value?: unknown };
/** Topic value shapes accepted from Soroban RPC event responses. */
export type RpcTopicValue = string | number | bigint | boolean | null | { type: string; value?: unknown };

const EVENT_SPECS = [
  {
    "name": "DelegateGranted",
    "topics": [
      {
        "name": "stream_id",
        "type": "u64"
      },
      {
        "name": "delegator",
        "type": "Address"
      },
      {
        "name": "delegate",
        "type": "Address"
      }
    ],
    "data": [
      {
        "name": "permissions",
        "type": "u32"
      },
      {
        "name": "expires_at",
        "type": "u64"
      }
    ]
  },
  {
    "name": "DelegateRevoked",
    "topics": [
      {
        "name": "stream_id",
        "type": "u64"
      },
      {
        "name": "delegator",
        "type": "Address"
      },
      {
        "name": "delegate",
        "type": "Address"
      }
    ],
    "data": [
      {
        "name": "permissions",
        "type": "u32"
      }
    ]
  },
  {
    "name": "Cancelled",
    "topics": [
      {
        "name": "stream_id",
        "type": "u64"
      },
      {
        "name": "sender",
        "type": "Address"
      },
      {
        "name": "recipient",
        "type": "Address"
      }
    ],
    "data": [
      {
        "name": "refunded",
        "type": "i128"
      },
      {
        "name": "vested",
        "type": "i128"
      },
      {
        "name": "withdrawn",
        "type": "i128"
      },
      {
        "name": "end_time",
        "type": "u64"
      }
    ]
  },
  {
    "name": "Paused",
    "topics": [
      {
        "name": "stream_id",
        "type": "u64"
      },
      {
        "name": "sender",
        "type": "Address"
      }
    ],
    "data": [
      {
        "name": "paused_at",
        "type": "u64"
      },
      {
        "name": "paused_total",
        "type": "u64"
      }
    ]
  },
  {
    "name": "RecipientTransferred",
    "topics": [
      {
        "name": "stream_id",
        "type": "u64"
      },
      {
        "name": "old_recipient",
        "type": "Address"
      },
      {
        "name": "new_recipient",
        "type": "Address"
      }
    ],
    "data": []
  },
  {
    "name": "Resumed",
    "topics": [
      {
        "name": "stream_id",
        "type": "u64"
      },
      {
        "name": "sender",
        "type": "Address"
      }
    ],
    "data": [
      {
        "name": "paused_duration",
        "type": "u64"
      },
      {
        "name": "paused_total",
        "type": "u64"
      }
    ]
  },
  {
    "name": "StreamCreated",
    "topics": [
      {
        "name": "stream_id",
        "type": "u64"
      },
      {
        "name": "sender",
        "type": "Address"
      },
      {
        "name": "recipient",
        "type": "Address"
      }
    ],
    "data": [
      {
        "name": "token",
        "type": "Address"
      },
      {
        "name": "deposited",
        "type": "i128"
      },
      {
        "name": "start_time",
        "type": "u64"
      },
      {
        "name": "end_time",
        "type": "u64"
      },
      {
        "name": "cliff_time",
        "type": "u64"
      },
      {
        "name": "cancellable",
        "type": "bool"
      },
      {
        "name": "pausable",
        "type": "bool"
      },
      {
        "name": "transferable",
        "type": "bool"
      }
    ]
  },
  {
    "name": "ToppedUp",
    "topics": [
      {
        "name": "stream_id",
        "type": "u64"
      },
      {
        "name": "sender",
        "type": "Address"
      }
    ],
    "data": [
      {
        "name": "amount",
        "type": "i128"
      },
      {
        "name": "deposited",
        "type": "i128"
      },
      {
        "name": "end_time",
        "type": "u64"
      }
    ]
  },
  {
    "name": "TtlExtended",
    "topics": [
      {
        "name": "stream_id",
        "type": "u64"
      }
    ],
    "data": [
      {
        "name": "extended_to_ledgers",
        "type": "u32"
      }
    ]
  },
  {
    "name": "Withdrawn",
    "topics": [
      {
        "name": "stream_id",
        "type": "u64"
      },
      {
        "name": "recipient",
        "type": "Address"
      }
    ],
    "data": [
      {
        "name": "amount",
        "type": "i128"
      },
      {
        "name": "withdrawn",
        "type": "i128"
      },
      {
        "name": "deposited",
        "type": "i128"
      },
      {
        "name": "status",
        "type": "StreamStatus"
      }
    ]
  }
] as const;
const EVENT_NAMES = EVENT_SPECS.map((event) => event.name);

let cachedSpec: Spec | null | undefined;

async function loadContractSpec(): Promise<Spec | undefined> {
  if (cachedSpec !== undefined) {
    return cachedSpec ?? undefined;
  }

  for (const candidate of wasmCandidates) {
    try {
      const wasm = await fs.readFile(candidate);
      cachedSpec = Spec.fromWasm(new Uint8Array(wasm));
      return cachedSpec;
    } catch {
      // A compiled Wasm may not exist in the workspace yet; this module still
      // exposes the typed ABI definitions for callers using the checked-in spec.
    }
  }

  cachedSpec = null;
  return undefined;
}

function decodeFromAbi(name: string, topics: RpcTopicValue[], value: RpcEventValue): Record<string, unknown> | undefined {
  const eventSpec = EVENT_SPECS.find((spec) => spec.name === name);
  if (!eventSpec) {
    return undefined;
  }

  const dataObject = typeof value === "object" && value !== null && !Array.isArray(value) && !("type" in value)
    ? (value as Record<string, unknown>)
    : {};

  const topicObject = Object.fromEntries(
    eventSpec.topics.map((field, index) => [field.name, topics[index] ?? undefined])
  );

  const dataObjectDecoded = Object.fromEntries(
    eventSpec.data
      .map((field) => [field.name, dataObject[field.name] ?? undefined])
      .filter(([, value]) => value !== undefined)
  );

  return {
    name,
    topics: topicObject,
    data: dataObjectDecoded,
  };
}

export type PerpetuaEventValidationErrorCode =
  | "INVALID_EVENT_INPUT"
  | "EMPTY_EVENT_NAME"
  | "UNKNOWN_EVENT_NAME"
  | "INVALID_TOPICS"
  | "INVALID_PAYLOAD"
  | "PAYLOAD_TOO_LARGE"
  | "INVALID_HEX_PAYLOAD"
  | "INVALID_QUANTITY"
  | "QUANTITY_OUT_OF_RANGE"
  | "DUPLICATE_ENTRY";

export class PerpetuaEventValidationError extends Error {
  readonly code: PerpetuaEventValidationErrorCode;
  readonly constraint: string;

  constructor(code: PerpetuaEventValidationErrorCode, constraint: string, message: string) {
    super(`${code}: ${message}`);
    this.name = "PerpetuaEventValidationError";
    this.code = code;
    this.constraint = constraint;
  }
}

export const MAX_EVENT_PAYLOAD_BYTES = 64 * 1024;
export const MAX_EVENT_TOPICS = 32;
export const MAX_EVENT_ENTRIES = 256;
export const MAX_U64 = (1n << 64n) - 1n;
export const MAX_U32 = (1n << 32n) - 1n;
export const MIN_I128 = -(1n << 127n);
export const MAX_I128 = (1n << 127n) - 1n;

const HEX_PAYLOAD_PATTERN = /^(?:0x)?[0-9a-fA-F]*$/;

function assertNonEmptyEventName(name: unknown, context: string): string {
  if (typeof name !== "string" || name.trim().length === 0) {
    throw new PerpetuaEventValidationError(
      "EMPTY_EVENT_NAME",
      "eventName.nonEmpty",
      `${context}: event name must be a non-empty string`,
    );
  }
  return name;
}

function assertKnownEventName(name: string, context: string): void {
  if (!EVENT_NAMES.includes(name)) {
    throw new PerpetuaEventValidationError(
      "UNKNOWN_EVENT_NAME",
      "eventName.known",
      `${context}: unknown event name "${name}"`,
    );
  }
}

function assertValidTopics(topics: unknown, context: string): RpcTopicValue[] {
  if (!Array.isArray(topics)) {
    throw new PerpetuaEventValidationError(
      "INVALID_TOPICS",
      "topics.array",
      `${context}: topics must be an array`,
    );
  }
  if (topics.length > MAX_EVENT_TOPICS) {
    throw new PerpetuaEventValidationError(
      "PAYLOAD_TOO_LARGE",
      `topics.length<=${MAX_EVENT_TOPICS}`,
      `${context}: topics length ${topics.length} exceeds maximum of ${MAX_EVENT_TOPICS}`,
    );
  }
  return topics as RpcTopicValue[];
}

function assertValidPayload(value: unknown, context: string): RpcEventValue {
  if (value === null || value === undefined) {
    throw new PerpetuaEventValidationError(
      "INVALID_PAYLOAD",
      "payload.nonNull",
      `${context}: event payload must not be null or undefined`,
    );
  }
  if (typeof value !== "object") {
    throw new PerpetuaEventValidationError(
      "INVALID_PAYLOAD",
      "payload.object",
      `${context}: event payload must be an object, array, or string`,
    );
  }
  let serialized: string;
  try {
    serialized = JSON.stringify(value, (_key, val) => (typeof val === "bigint" ? val.toString() : val));
  } catch {
    throw new PerpetuaEventValidationError(
      "INVALID_PAYLOAD",
      "payload.serializable",
      `${context}: event payload is not serializable`,
    );
  }
  const byteLength = Buffer.byteLength(serialized ?? "", "utf8");
  if (byteLength > MAX_EVENT_PAYLOAD_BYTES) {
    throw new PerpetuaEventValidationError(
      "PAYLOAD_TOO_LARGE",
      `payload.bytes<=${MAX_EVENT_PAYLOAD_BYTES}`,
      `${context}: payload size ${byteLength} bytes exceeds maximum of ${MAX_EVENT_PAYLOAD_BYTES}`,
    );
  }
  return value as RpcEventValue;
}

function assertValidHexPayload(value: unknown, context: string): void {
  if (typeof value !== "string") {
    return;
  }
  if (!HEX_PAYLOAD_PATTERN.test(value)) {
    throw new PerpetuaEventValidationError(
      "INVALID_HEX_PAYLOAD",
      "payload.hex",
      `${context}: payload string is not a valid hex/byte encoding`,
    );
  }
  const digits = value.startsWith("0x") ? value.slice(2) : value;
  if (digits.length % 2 !== 0) {
    throw new PerpetuaEventValidationError(
      "INVALID_HEX_PAYLOAD",
      "payload.hex.evenLength",
      `${context}: hex payload must have an even number of digits`,
    );
  }
}

function assertBoundedQuantity(
  value: unknown,
  field: string,
  min: bigint,
  max: bigint,
  context: string,
): void {
  if (value === undefined || value === null) {
    return;
  }
  let numeric: bigint;
  if (typeof value === "bigint") {
    numeric = value;
  } else if (typeof value === "number") {
    if (!Number.isFinite(value) || !Number.isInteger(value)) {
      throw new PerpetuaEventValidationError(
        "INVALID_QUANTITY",
        `${field}.integer`,
        `${context}: ${field} must be a finite integer`,
      );
    }
    numeric = BigInt(value);
  } else if (typeof value === "string" && /^-?\d+$/.test(value.trim())) {
    numeric = BigInt(value.trim());
  } else {
    throw new PerpetuaEventValidationError(
      "INVALID_QUANTITY",
      `${field}.type`,
      `${context}: ${field} must be a bigint, integer number, or integer string`,
    );
  }
  if (numeric < min || numeric > max) {
    throw new PerpetuaEventValidationError(
      "QUANTITY_OUT_OF_RANGE",
      `${field}.range`,
      `${context}: ${field} value ${numeric.toString()} is outside allowed range [${min.toString()}, ${max.toString()}]`,
    );
  }
}

function assertNoDuplicateEntries(entries: unknown, context: string): void {
  if (!Array.isArray(entries)) {
    return;
  }
  if (entries.length > MAX_EVENT_ENTRIES) {
    throw new PerpetuaEventValidationError(
      "PAYLOAD_TOO_LARGE",
      `entries.length<=${MAX_EVENT_ENTRIES}`,
      `${context}: entry count ${entries.length} exceeds maximum of ${MAX_EVENT_ENTRIES}`,
    );
  }
  const seen = new Set<string>();
  for (const entry of entries) {
    let key: string;
    try {
      key = typeof entry === "object" && entry !== null
        ? JSON.stringify(entry, (_k, v) => (typeof v === "bigint" ? v.toString() : v))
        : String(entry);
    } catch {
      key = String(entry);
    }
    if (seen.has(key)) {
      throw new PerpetuaEventValidationError(
        "DUPLICATE_ENTRY",
        "entries.unique",
        `${context}: duplicate entry detected`,
      );
    }
    seen.add(key);
  }
}

function validateEventBoundary(
  eventName: unknown,
  topics: unknown,
  value: unknown,
  context: string,
  options: { requireKnownName?: boolean } = {},
): { eventName: string; topics: RpcTopicValue[]; value: RpcEventValue } {
  const name = assertNonEmptyEventName(eventName, context);
  if (options.requireKnownName) {
    assertKnownEventName(name, context);
  }
  const validTopics = assertValidTopics(topics, context);
  const validValue = assertValidPayload(value, context);
  assertValidHexPayload(validValue, context);
  assertNoDuplicateEntries(validTopics, context);
  if (typeof validValue === "object" && validValue !== null && !Array.isArray(validValue)) {
    const record = validValue as Record<string, unknown>;
    assertNoDuplicateEntries(Object.keys(record), context);
    assertBoundedQuantity(record.stream_id, "stream_id", 0n, MAX_U64, context);
    assertBoundedQuantity(record.permissions, "permissions", 0n, MAX_U32, context);
    assertBoundedQuantity(record.expires_at, "expires_at", 0n, MAX_U64, context);
    assertBoundedQuantity(record.refunded, "refunded", MIN_I128, MAX_I128, context);
    assertBoundedQuantity(record.vested, "vested", MIN_I128, MAX_I128, context);
    assertBoundedQuantity(record.withdrawn, "withdrawn", MIN_I128, MAX_I128, context);
    assertBoundedQuantity(record.end_time, "end_time", 0n, MAX_U64, context);
  }
  return { eventName: name, topics: validTopics, value: validValue };
}

export async function parsePerpetuaEvent(
  eventOrName: string | { name?: string; topics?: RpcTopicValue[]; data?: RpcEventValue; value?: RpcEventValue },
  maybeTopics?: RpcTopicValue[],
  maybeValue?: RpcEventValue,
): Promise<PerpetuaEvent | undefined> {
  if (eventOrName === null || eventOrName === undefined) {
    throw new PerpetuaEventValidationError(
      "INVALID_EVENT_INPUT",
      "eventOrName.nonNull",
      "parsePerpetuaEvent: eventOrName must be a string or event object",
    );
  }
  if (typeof eventOrName !== "string" && typeof eventOrName !== "object") {
    throw new PerpetuaEventValidationError(
      "INVALID_EVENT_INPUT",
      "eventOrName.type",
      "parsePerpetuaEvent: eventOrName must be a string or event object",
    );
  }

  const rawEventName = typeof eventOrName === "string" ? eventOrName : (eventOrName.name ?? "");
  const rawTopics = typeof eventOrName === "string" ? (maybeTopics ?? []) : (eventOrName.topics ?? []);
  const rawValue = typeof eventOrName === "string" ? (maybeValue ?? {}) : (eventOrName.data ?? eventOrName.value ?? {});

  const { eventName, topics, value } = validateEventBoundary(
    rawEventName,
    rawTopics,
    rawValue,
    "parsePerpetuaEvent",
  );
=======

  interface ContractSpecEventParser {
    parseEvent(
      eventTopics: RpcTopicValue[],
      eventValue: RpcEventValue,
    ): { name?: string; data?: Record<string, unknown> } | undefined;
  }

  const spec = await loadContractSpec();
  if (spec) {
    try {
      const parser = spec as unknown as ContractSpecEventParser;
      const parsed = parser.parseEvent(topics, value);
      if (parsed && parsed.name && EVENT_NAMES.includes(parsed.name)) {
        return parsed as PerpetuaEvent;
      }
    } catch {
      // Fall back to the generated ABI mapping when the contract Wasm is not built.
    }
  }

  if (!eventName) {
    return undefined;
  }

  const decoded = decodeFromAbi(eventName, topics, value);
  return decoded as PerpetuaEvent | undefined;
}

/**
 * Decode an RPC event as `DelegateGranted` using the checked-in ABI field layout.
 *
 * The event name may be omitted when the caller already knows this decoder is
 * appropriate. A missing event or a different explicit name returns
 * undefined. This is a shape decoder only; it does not authenticate the RPC
 * response or validate contract authorization/state.
 *
 * @param event RPC event topics and data/value; may be undefined.
 * @returns The typed `DelegateGranted` payload, or undefined for no match.
 */
export function decodeDelegateGrantedEvent(event: { name?: string; topics?: RpcTopicValue[]; data?: RpcEventValue; value?: RpcEventValue } | undefined): DelegateGrantedEvent | undefined {
  if (!event) {
    return undefined;
  }

  const { eventName, topics, value } = validateEventBoundary(
    event.name ?? "DelegateGranted",
    event.topics ?? [],
    event.data ?? event.value ?? {},
    "decodeDelegateGrantedEvent",
    { requireKnownName: true },
  );
  const decoded = decodeFromAbi(eventName, topics, value);

  if (!decoded || decoded.name !== "DelegateGranted") {
    return undefined;
  }

  return {
    name: "DelegateGranted",
    topics: Object.fromEntries([{"name":"stream_id","type":"u64"},{"name":"delegator","type":"Address"},{"name":"delegate","type":"Address"}].map((field, index) => [field.name, topics[index] ?? undefined])),
    data: Object.fromEntries([{"name":"permissions","type":"u32"},{"name":"expires_at","type":"u64"}].map((field) => [field.name, (typeof value === "object" && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>)[field.name] : undefined) ?? undefined]).filter(([, val]) => val !== undefined)),
  } as DelegateGrantedEvent;
}

/**
 * Decode an RPC event as `DelegateRevoked` using the checked-in ABI field layout.
 *
 * The event name may be omitted when the caller already knows this decoder is
 * appropriate. A missing event or a different explicit name returns
 * undefined. This is a shape decoder only; it does not authenticate the RPC
 * response or validate contract authorization/state.
 *
 * @param event RPC event topics and data/value; may be undefined.
 * @returns The typed `DelegateRevoked` payload, or undefined for no match.
 */
export function decodeDelegateRevokedEvent(event: { name?: string; topics?: RpcTopicValue[]; data?: RpcEventValue; value?: RpcEventValue } | undefined): DelegateRevokedEvent | undefined {
  if (!event) {
    return undefined;
  }

  const { eventName, topics, value } = validateEventBoundary(
    event.name ?? "DelegateRevoked",
    event.topics ?? [],
    event.data ?? event.value ?? {},
    "decodeDelegateRevokedEvent",
    { requireKnownName: true },
  );
  const decoded = decodeFromAbi(eventName, topics, value);

  if (!decoded || decoded.name !== "DelegateRevoked") {
    return undefined;
  }

  return {
    name: "DelegateRevoked",
    topics: Object.fromEntries([{"name":"stream_id","type":"u64"},{"name":"delegator","type":"Address"},{"name":"delegate","type":"Address"}].map((field, index) => [field.name, topics[index] ?? undefined])),
    data: Object.fromEntries([{"name":"permissions","type":"u32"}].map((field) => [field.name, (typeof value === "object" && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>)[field.name] : undefined) ?? undefined]).filter(([, val]) => val !== undefined)),
  } as DelegateRevokedEvent;
}

/**
 * Decode an RPC event as `Cancelled` using the checked-in ABI field layout.
 *
 * The event name may be omitted when the caller already knows this decoder is
 * appropriate. A missing event or a different explicit name returns
 * undefined. This is a shape decoder only; it does not authenticate the RPC
 * response or validate contract authorization/state.
 *
 * @param event RPC event topics and data/value; may be undefined.
 * @returns The typed `Cancelled` payload, or undefined for no match.
 */
export function decodeCancelledEvent(event: { name?: string; topics?: RpcTopicValue[]; data?: RpcEventValue; value?: RpcEventValue } | undefined): CancelledEvent | undefined {
  if (!event) {
    return undefined;
  }

  const { eventName, topics, value } = validateEventBoundary(
    event.name ?? "Cancelled",
    event.topics ?? [],
    event.data ?? event.value ?? {},
    "decodeCancelledEvent",
    { requireKnownName: true },
  );
  const decoded = decodeFromAbi(eventName, topics, value);

  if (!decoded || decoded.name !== "Cancelled") {
    return undefined;
  }

  return {
    name: "Cancelled",
    topics: Object.fromEntries([{"name":"stream_id","type":"u64"},{"name":"sender","type":"Address"},{"name":"recipient","type":"Address"}].map((field, index) => [field.name, topics[index] ?? undefined])),
    data: Object.fromEntries([{"name":"refunded","type":"i128"},{"name":"vested","type":"i128"},{"name":"withdrawn","type":"i128"},{"name":"end_time","type":"u64"}].map((field) => [field.name, (typeof value === "object" && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>)[field.name] : undefined) ?? undefined]).filter(([, val]) => val !== undefined)),
  } as CancelledEvent;
}

/**
 * Decode an RPC event as `Paused` using the checked-in ABI field layout.
 *
 * The event name may be omitted when the caller already knows this decoder is
 * appropriate. A missing event or a different explicit name returns
 * undefined. This is a shape decoder only; it does not authenticate the RPC
 * response or validate contract authorization/state.
 *
 * @param event RPC event topics and data/value; may be undefined.
 * @returns The typed `Paused` payload, or undefined for no match.
 */
export function decodePausedEvent(event: { name?: string; topics?: RpcTopicValue[]; data?: RpcEventValue; value?: RpcEventValue } | undefined): PausedEvent | undefined {
  if (!event) {
    return undefined;
  }

  const eventName = event.name ?? "Paused";
  const topics = event.topics ?? [];
  const value = event.data ?? event.value ?? {};
  const decoded = decodeFromAbi(eventName, topics, value);

  if (!decoded || decoded.name !== "Paused") {
    return undefined;
  }

  return {
    name: "Paused",
    topics: Object.fromEntries([{"name":"stream_id","type":"u64"},{"name":"sender","type":"Address"}].map((field, index) => [field.name, topics[index] ?? undefined])),
    data: Object.fromEntries([{"name":"paused_at","type":"u64"},{"name":"paused_total","type":"u64"}].map((field) => [field.name, (typeof value === "object" && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>)[field.name] : undefined) ?? undefined]).filter(([, val]) => val !== undefined)),
  } as PausedEvent;
}

/**
 * Decode an RPC event as `RecipientTransferred` using the checked-in ABI field layout.
 *
 * The event name may be omitted when the caller already knows this decoder is
 * appropriate. A missing event or a different explicit name returns
 * undefined. This is a shape decoder only; it does not authenticate the RPC
 * response or validate contract authorization/state.
 *
 * @param event RPC event topics and data/value; may be undefined.
 * @returns The typed `RecipientTransferred` payload, or undefined for no match.
 */
export function decodeRecipientTransferredEvent(event: { name?: string; topics?: RpcTopicValue[]; data?: RpcEventValue; value?: RpcEventValue } | undefined): RecipientTransferredEvent | undefined {
  if (!event) {
    return undefined;
  }

  const eventName = event.name ?? "RecipientTransferred";
  const topics = event.topics ?? [];
  const value = event.data ?? event.value ?? {};
  const decoded = decodeFromAbi(eventName, topics, value);

  if (!decoded || decoded.name !== "RecipientTransferred") {
    return undefined;
  }

  return {
    name: "RecipientTransferred",
    topics: Object.fromEntries([{"name":"stream_id","type":"u64"},{"name":"old_recipient","type":"Address"},{"name":"new_recipient","type":"Address"}].map((field, index) => [field.name, topics[index] ?? undefined])),
    data: Object.fromEntries([].map((field) => [field.name, (typeof value === "object" && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>)[field.name] : undefined) ?? undefined]).filter(([, val]) => val !== undefined)),
  } as RecipientTransferredEvent;
}

/**
 * Decode an RPC event as `Resumed` using the checked-in ABI field layout.
 *
 * The event name may be omitted when the caller already knows this decoder is
 * appropriate. A missing event or a different explicit name returns
 * undefined. This is a shape decoder only; it does not authenticate the RPC
 * response or validate contract authorization/state.
 *
 * @param event RPC event topics and data/value; may be undefined.
 * @returns The typed `Resumed` payload, or undefined for no match.
 */
export function decodeResumedEvent(event: { name?: string; topics?: RpcTopicValue[]; data?: RpcEventValue; value?: RpcEventValue } | undefined): ResumedEvent | undefined {
  if (!event) {
    return undefined;
  }

  const eventName = event.name ?? "Resumed";
  const topics = event.topics ?? [];
  const value = event.data ?? event.value ?? {};
  const decoded = decodeFromAbi(eventName, topics, value);

  if (!decoded || decoded.name !== "Resumed") {
    return undefined;
  }

  return {
    name: "Resumed",
    topics: Object.fromEntries([{"name":"stream_id","type":"u64"},{"name":"sender","type":"Address"}].map((field, index) => [field.name, topics[index] ?? undefined])),
    data: Object.fromEntries([{"name":"paused_duration","type":"u64"},{"name":"paused_total","type":"u64"}].map((field) => [field.name, (typeof value === "object" && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>)[field.name] : undefined) ?? undefined]).filter(([, val]) => val !== undefined)),
  } as ResumedEvent;
}

/**
 * Decode an RPC event as `StreamCreated` using the checked-in ABI field layout.
 *
 * The event name may be omitted when the caller already knows this decoder is
 * appropriate. A missing event or a different explicit name returns
 * undefined. This is a shape decoder only; it does not authenticate the RPC
 * response or validate contract authorization/state.
 *
 * @param event RPC event topics and data/value; may be undefined.
 * @returns The typed `StreamCreated` payload, or undefined for no match.
 */
export function decodeStreamCreatedEvent(event: { name?: string; topics?: RpcTopicValue[]; data?: RpcEventValue; value?: RpcEventValue } | undefined): StreamCreatedEvent | undefined {
  if (!event) {
    return undefined;
  }

  const eventName = event.name ?? "StreamCreated";
  const topics = event.topics ?? [];
  const value = event.data ?? event.value ?? {};
  const decoded = decodeFromAbi(eventName, topics, value);

  if (!decoded || decoded.name !== "StreamCreated") {
    return undefined;
  }

  return {
    name: "StreamCreated",
    topics: Object.fromEntries([{"name":"stream_id","type":"u64"},{"name":"sender","type":"Address"},{"name":"recipient","type":"Address"}].map((field, index) => [field.name, topics[index] ?? undefined])),
    data: Object.fromEntries([{"name":"token","type":"Address"},{"name":"deposited","type":"i128"},{"name":"start_time","type":"u64"},{"name":"end_time","type":"u64"},{"name":"cliff_time","type":"u64"},{"name":"cancellable","type":"bool"},{"name":"pausable","type":"bool"},{"name":"transferable","type":"bool"}].map((field) => [field.name, (typeof value === "object" && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>)[field.name] : undefined) ?? undefined]).filter(([, val]) => val !== undefined)),
  } as StreamCreatedEvent;
}

/**
 * Decode an RPC event as `ToppedUp` using the checked-in ABI field layout.
 *
 * The event name may be omitted when the caller already knows this decoder is
 * appropriate. A missing event or a different explicit name returns
 * undefined. This is a shape decoder only; it does not authenticate the RPC
 * response or validate contract authorization/state.
 *
 * @param event RPC event topics and data/value; may be undefined.
 * @returns The typed `ToppedUp` payload, or undefined for no match.
 */
export function decodeToppedUpEvent(event: { name?: string; topics?: RpcTopicValue[]; data?: RpcEventValue; value?: RpcEventValue } | undefined): ToppedUpEvent | undefined {
  if (!event) {
    return undefined;
  }

  const eventName = event.name ?? "ToppedUp";
  const topics = event.topics ?? [];
  const value = event.data ?? event.value ?? {};
  const decoded = decodeFromAbi(eventName, topics, value);

  if (!decoded || decoded.name !== "ToppedUp") {
    return undefined;
  }

  return {
    name: "ToppedUp",
    topics: Object.fromEntries([{"name":"stream_id","type":"u64"},{"name":"sender","type":"Address"}].map((field, index) => [field.name, topics[index] ?? undefined])),
    data: Object.fromEntries([{"name":"amount","type":"i128"},{"name":"deposited","type":"i128"},{"name":"end_time","type":"u64"}].map((field) => [field.name, (typeof value === "object" && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>)[field.name] : undefined) ?? undefined]).filter(([, val]) => val !== undefined)),
  } as ToppedUpEvent;
}

/**
 * Decode an RPC event as `TtlExtended` using the checked-in ABI field layout.
 *
 * The event name may be omitted when the caller already knows this decoder is
 * appropriate. A missing event or a different explicit name returns
 * undefined. This is a shape decoder only; it does not authenticate the RPC
 * response or validate contract authorization/state.
 *
 * @param event RPC event topics and data/value; may be undefined.
 * @returns The typed `TtlExtended` payload, or undefined for no match.
 */
export function decodeTtlExtendedEvent(event: { name?: string; topics?: RpcTopicValue[]; data?: RpcEventValue; value?: RpcEventValue } | undefined): TtlExtendedEvent | undefined {
  if (!event) {
    return undefined;
  }

  const eventName = event.name ?? "TtlExtended";
  const topics = event.topics ?? [];
  const value = event.data ?? event.value ?? {};
  const decoded = decodeFromAbi(eventName, topics, value);

  if (!decoded || decoded.name !== "TtlExtended") {
    return undefined;
  }

  return {
    name: "TtlExtended",
    topics: Object.fromEntries([{"name":"stream_id","type":"u64"}].map((field, index) => [field.name, topics[index] ?? undefined])),
    data: Object.fromEntries([{"name":"extended_to_ledgers","type":"u32"}].map((field) => [field.name, (typeof value === "object" && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>)[field.name] : undefined) ?? undefined]).filter(([, val]) => val !== undefined)),
  } as TtlExtendedEvent;
}

/**
 * Decode an RPC event as `Withdrawn` using the checked-in ABI field layout.
 *
 * The event name may be omitted when the caller already knows this decoder is
 * appropriate. A missing event or a different explicit name returns
 * undefined. This is a shape decoder only; it does not authenticate the RPC
 * response or validate contract authorization/state.
 *
 * @param event RPC event topics and data/value; may be undefined.
 * @returns The typed `Withdrawn` payload, or undefined for no match.
 */
export function decodeWithdrawnEvent(event: { name?: string; topics?: RpcTopicValue[]; data?: RpcEventValue; value?: RpcEventValue } | undefined): WithdrawnEvent | undefined {
  if (!event) {
    return undefined;
  }

  const eventName = event.name ?? "Withdrawn";
  const topics = event.topics ?? [];
  const value = event.data ?? event.value ?? {};
  const decoded = decodeFromAbi(eventName, topics, value);

  if (!decoded || decoded.name !== "Withdrawn") {
    return undefined;
  }

  return {
    name: "Withdrawn",
    topics: Object.fromEntries([{"name":"stream_id","type":"u64"},{"name":"recipient","type":"Address"}].map((field, index) => [field.name, topics[index] ?? undefined])),
    data: Object.fromEntries([{"name":"amount","type":"i128"},{"name":"withdrawn","type":"i128"},{"name":"deposited","type":"i128"},{"name":"status","type":"StreamStatus"}].map((field) => [field.name, (typeof value === "object" && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>)[field.name] : undefined) ?? undefined]).filter(([, val]) => val !== undefined)),
  } as WithdrawnEvent;
}


/** Union of all event payload types described by the checked-in stream ABI. */
export type PerpetuaEvent = DelegateGrantedEvent | DelegateRevokedEvent | CancelledEvent | PausedEvent | RecipientTransferredEvent | ResumedEvent | StreamCreatedEvent | ToppedUpEvent | TtlExtendedEvent | WithdrawnEvent;

/** ABI event names supported by the generated stream-event decoders. */
export const PERPETUA_EVENT_NAMES = EVENT_NAMES;
