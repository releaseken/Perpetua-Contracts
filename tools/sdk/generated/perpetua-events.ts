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

/**
 * Decode a raw event using the contract specification when available, with
 * the checked-in ABI mapping as a fallback.
 *
 * Supply either an event object from RPC or an event name with its topics and
 * value. Unknown/missing event names and events that cannot be mapped return
 * undefined; malformed specification parsing falls back to the ABI mapping.
 * Decoding only interprets event data: RPC results remain untrusted and this
 * function does not verify transaction success, authorization, or state.
 *
 * @param eventOrName RPC-shaped event data, or the event name for the
 *   positional overload.
 * @param maybeTopics Topics when eventOrName is a string; otherwise ignored.
 * @param maybeValue Event value when eventOrName is a string; otherwise
 *   ignored.
 * @returns The matching typed event, or undefined if it is not recognized.
 *
 * @example
 * ```typescript
 * const event = await parsePerpetuaEvent("StreamCreated", topics, value);
 * if (event?.name === "StreamCreated") {
 *   console.log(event.data.deposited);
 * }
 * ```
 */
export async function parsePerpetuaEvent(
  eventOrName: string | { name?: string; topics?: RpcTopicValue[]; data?: RpcEventValue; value?: RpcEventValue },
  maybeTopics?: RpcTopicValue[],
  maybeValue?: RpcEventValue,
): Promise<PerpetuaEvent | undefined> {
  const eventName = typeof eventOrName === "string" ? eventOrName : (eventOrName.name ?? "");
  const topics = typeof eventOrName === "string" ? (maybeTopics ?? []) : (eventOrName.topics ?? []);
  const value = typeof eventOrName === "string" ? (maybeValue ?? {}) : (eventOrName.data ?? eventOrName.value ?? {});

  const spec = await loadContractSpec();
  if (spec) {
    try {
      const parsed = spec.parseEvent(topics as any, value as any) as { name?: string; data?: Record<string, unknown> } | undefined;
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

  const eventName = event.name ?? "DelegateGranted";
  const topics = event.topics ?? [];
  const value = event.data ?? event.value ?? {};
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

  const eventName = event.name ?? "DelegateRevoked";
  const topics = event.topics ?? [];
  const value = event.data ?? event.value ?? {};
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

  const eventName = event.name ?? "Cancelled";
  const topics = event.topics ?? [];
  const value = event.data ?? event.value ?? {};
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
