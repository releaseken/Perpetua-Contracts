import { describe, it, expect, vi, beforeEach } from 'vitest';

// ---------------------------------------------------------------------------
// Module under test (imported lazily so we can assert fail-fast behaviour
// without triggering any I/O). The module is expected to export the four
// public entrypoints plus a deterministic error type/code surface.
// ---------------------------------------------------------------------------
import {
  parsePerpetuaEvent,
  decodeDelegateGrantedEvent,
  decodeDelegateRevokedEvent,
  decodeCancelledEvent,
} from './generated/perpetua-events';

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/**
 * Extracts a deterministic error code from whatever shape the module throws.
 * Supports:
 *  - Error instances with a `.code` property
 *  - Plain objects with `.code` / `.message`
 *  - Strings
 */
function getErrorCode(err: unknown): string | undefined {
  if (err && typeof err === 'object') {
    const anyErr = err as { code?: unknown; message?: unknown };
    if (typeof anyErr.code === 'string') return anyErr.code;
    if (typeof anyErr.message === 'string') return anyErr.message;
  }
  if (typeof err === 'string') return err;
  return undefined;
}

function getErrorMessage(err: unknown): string | undefined {
  if (err && typeof err === 'object') {
    const anyErr = err as { message?: unknown };
    if (typeof anyErr.message === 'string') return anyErr.message;
  }
  if (typeof err === 'string') return err;
  return undefined;
}

/**
 * Runs `fn` and returns the thrown error, failing the test if it does not throw.
 */
function captureThrow(fn: () => unknown): unknown {
  try {
    fn();
  } catch (err) {
    return err;
  }
  throw new Error('Expected function to throw, but it did not.');
}

/**
 * Asserts that `fn` throws an error whose code/message matches `expected`.
 * Matching is case-insensitive substring based to remain resilient to
 * message wording while still asserting determinism.
 */
function expectValidationError(fn: () => unknown, expected: string | RegExp) {
  const err = captureThrow(fn);
  const code = getErrorCode(err);
  const message = getErrorMessage(err);
  const haystack = `${code ?? ''} ${message ?? ''}`;

  if (expected instanceof RegExp) {
    expect(haystack).toMatch(expected);
  } else {
    expect(haystack.toLowerCase()).toContain(expected.toLowerCase());
  }
  return err;
}

// ---------------------------------------------------------------------------
// Shared fixtures
// ---------------------------------------------------------------------------

const VALID_ADDRESS = '0x1234567890abcdef1234567890abcdef12345678';
const VALID_TX_HASH =
  '0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
const VALID_DELEGATE = '0xabcdefabcdefabcdefabcdefabcdefabcdefabcd';
const VALID_DELEGATOR = '0x1111111111111111111111111111111111111111';
const VALID_EVENT_ID = 'evt_1234567890';
const VALID_BLOCK_NUMBER = 12345678n;
const VALID_LOG_INDEX = 0;

// ---------------------------------------------------------------------------
// parsePerpetuaEvent()
// ---------------------------------------------------------------------------

describe('parsePerpetuaEvent()', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
  });

  describe('empty inputs', () => {
    it('rejects an empty raw payload string', () => {
      expectValidationError(() => parsePerpetuaEvent(''), /empty|required|invalid/i);
    });

    it('rejects a whitespace-only raw payload string', () => {
      expectValidationError(() => parsePerpetuaEvent('   \n\t  '), /empty|whitespace|invalid/i);
    });

    it('rejects an empty event id', () => {
      expectValidationError(
        () =>
          parsePerpetuaEvent({
            eventId: '',
            raw: '{}',
          } as never),
        /event.?id|empty|required/i,
      );
    });

    it('rejects an empty event name', () => {
      expectValidationError(
        () =>
          parsePerpetuaEvent({
            eventName: '',
            raw: '{}',
          } as never),
        /event.?name|empty|required/i,
      );
    });
  });

  describe('malformed inputs', () => {
    it('rejects a non-string, non-object payload', () => {
      expectValidationError(
        () => parsePerpetuaEvent(42 as never),
        /type|malformed|invalid/i,
      );
    });

    it('rejects a null payload', () => {
      expectValidationError(
        () => parsePerpetuaEvent(null as never),
        /null|empty|invalid/i,
      );
    });

    it('rejects an undefined payload', () => {
      expectValidationError(
        () => parsePerpetuaEvent(undefined as never),
        /undefined|empty|invalid/i,
      );
    });

    it('rejects malformed JSON in a raw payload string', () => {
      expectValidationError(
        () => parsePerpetuaEvent('{not valid json'),
        /json|malformed|parse/i,
      );
    });

    it('rejects a payload that is a JSON array instead of an object', () => {
      expectValidationError(
        () => parsePerpetuaEvent('[]'),
        /object|array|malformed|invalid/i,
      );
    });

    it('rejects a payload missing required fields', () => {
      expectValidationError(
        () => parsePerpetuaEvent('{}'),
        /missing|required|field/i,
      );
    });
  });

  describe('boundary inputs', () => {
    it('rejects a negative block number', () => {
      expectValidationError(
        () =>
          parsePerpetuaEvent({
            eventId: VALID_EVENT_ID,
            eventName: 'DelegateGranted',
            blockNumber: -1n,
            raw: '{}',
          } as never),
        /block.?number|negative|range/i,
      );
    });

    it('rejects a zero block number', () => {
      expectValidationError(
        () =>
          parsePerpetuaEvent({
            eventId: VALID_EVENT_ID,
            eventName: 'DelegateGranted',
            blockNumber: 0n,
            raw: '{}',
          } as never),
        /block.?number|zero|range/i,
      );
    });

    it('rejects a negative log index', () => {
      expectValidationError(
        () =>
          parsePerpetuaEvent({
            eventId: VALID_EVENT_ID,
            eventName: 'DelegateGranted',
            blockNumber: VALID_BLOCK_NUMBER,
            logIndex: -1,
            raw: '{}',
          } as never),
        /log.?index|negative|range/i,
      );
    });

    it('rejects a non-integer log index', () => {
      expectValidationError(
        () =>
          parsePerpetuaEvent({
            eventId: VALID_EVENT_ID,
            eventName: 'DelegateGranted',
            blockNumber: VALID_BLOCK_NUMBER,
            logIndex: 1.5,
            raw: '{}',
          } as never),
        /log.?index|integer|range/i,
      );
    });

    it('rejects a block number above the safe integer bound', () => {
      expectValidationError(
        () =>
          parsePerpetuaEvent({
            eventId: VALID_EVENT_ID,
            eventName: 'DelegateGranted',
            blockNumber: BigInt(Number.MAX_SAFE_INTEGER) + 1n,
            raw: '{}',
          } as never),
        /block.?number|range|overflow|max/i,
      );
    });
  });

  describe('oversized inputs', () => {
    it('rejects an oversized raw payload', () => {
      const oversized = 'x'.repeat(1024 * 1024 + 1);
      expectValidationError(
        () => parsePerpetuaEvent(oversized),
        /size|length|oversized|too large|max/i,
      );
    });

    it('rejects an oversized event id', () => {
      const oversizedId = 'e'.repeat(1024);
      expectValidationError(
        () =>
          parsePerpetuaEvent({
            eventId: oversizedId,
            eventName: 'DelegateGranted',
            raw: '{}',
          } as never),
        /event.?id|size|length|oversized|max/i,
      );
    });
  });

  describe('duplicate inputs', () => {
    it('rejects duplicate log identifiers in a batch', () => {
      expectValidationError(
        () =>
          parsePerpetuaEvent({
            events: [
              {
                eventId: VALID_EVENT_ID,
                eventName: 'DelegateGranted',
                blockNumber: VALID_BLOCK_NUMBER,
                logIndex: VALID_LOG_INDEX,
                raw: '{}',
              },
              {
                eventId: VALID_EVENT_ID,
                eventName: 'DelegateGranted',
                blockNumber: VALID_BLOCK_NUMBER,
                logIndex: VALID_LOG_INDEX,
                raw: '{}',
              },
            ],
          } as never),
        /duplicate|unique/i,
      );
    });
  });

  describe('fail-fast behaviour', () => {
    it('throws synchronously before any external I/O', () => {
      const fetchSpy = vi.spyOn(globalThis, 'fetch' as never).mockImplementation(
        (() => {
          throw new Error('fetch should not be called for invalid input');
        }) as never,
      );

      expect(() => parsePerpetuaEvent('')).toThrow();
      expect(fetchSpy).not.toHaveBeenCalled();
    });

    it('produces deterministic error codes across repeated invalid calls', () => {
      const first = captureThrow(() => parsePerpetuaEvent(''));
      const second = captureThrow(() => parsePerpetuaEvent(''));

      expect(getErrorCode(first)).toBeDefined();
      expect(getErrorCode(first)).toBe(getErrorCode(second));
      expect(getErrorMessage(first)).toBe(getErrorMessage(second));
    });
  });
});

// ---------------------------------------------------------------------------
// decodeDelegateGrantedEvent()
// ---------------------------------------------------------------------------

describe('decodeDelegateGrantedEvent()', () => {
  describe('empty inputs', () => {
    it('rejects an empty delegate address', () => {
      expectValidationError(
        () =>
          decodeDelegateGrantedEvent({
            delegate: '',
            delegator: VALID_DELEGATOR,
            amount: 1n,
          } as never),
        /delegate|empty|required/i,
      );
    });

    it('rejects an empty delegator address', () => {
      expectValidationError(
        () =>
          decodeDelegateGrantedEvent({
            delegate: VALID_DELEGATE,
            delegator: '',
            amount: 1n,
          } as never),
        /delegator|empty|required/i,
      );
    });

    it('rejects an empty raw log payload', () => {
      expectValidationError(
        () => decodeDelegateGrantedEvent({ raw: '' } as never),
        /raw|empty|required/i,
      );
    });
  });

  describe('malformed inputs', () => {
    it('rejects a non-hex delegate address', () => {
      expectValidationError(
        () =>
          decodeDelegateGrantedEvent({
            delegate: 'not-an-address',
            delegator: VALID_DELEGATOR,
            amount: 1n,
          } as never),
        /address|hex|malformed|invalid/i,
      );
    });

    it('rejects a delegate address with an invalid length', () => {
      expectValidationError(
        () =>
          decodeDelegateGrantedEvent({
            delegate: '0x1234',
            delegator: VALID_DELEGATOR,
            amount: 1n,
          } as never),
        /address|length|malformed|invalid/i,
      );
    });

    it('rejects a non-hex delegator address', () => {
      expectValidationError(
        () =>
          decodeDelegateGrantedEvent({
            delegate: VALID_DELEGATE,
            delegator: '0xZZZZ',
            amount: 1n,
          } as never),
        /address|hex|malformed|invalid/i,
      );
    });

    it('rejects a non-bigint amount', () => {
      expectValidationError(
        () =>
          decodeDelegateGrantedEvent({
            delegate: VALID_DELEGATE,
            delegator: VALID_DELEGATOR,
            amount: '100' as never,
          } as never),
        /amount|bigint|type|malformed/i,
      );
    });

    it('rejects a null argument', () => {
      expectValidationError(
        () => decodeDelegateGrantedEvent(null as never),
        /null|empty|invalid/i,
      );
    });

    it('rejects an undefined argument', () => {
      expectValidationError(
        () => decodeDelegateGrantedEvent(undefined as never),
        /undefined|empty|invalid/i,
      );
    });
  });

  describe('boundary inputs', () => {
    it('rejects a zero amount', () => {
      expectValidationError(
        () =>
          decodeDelegateGrantedEvent({
            delegate: VALID_DELEGATE,
            delegator: VALID_DELEGATOR,
            amount: 0n,
          } as never),
        /amount|zero|positive|range/i,
      );
    });

    it('rejects a negative amount', () => {
      expectValidationError(
        () =>
          decodeDelegateGrantedEvent({
            delegate: VALID_DELEGATE,
            delegator: VALID_DELEGATOR,
            amount: -1n,
          } as never),
        /amount|negative|positive|range/i,
      );
    });

    it('rejects an amount exceeding the maximum uint256 bound', () => {
      const maxUint256 = (1n << 256n) - 1n;
      expectValidationError(
        () =>
          decodeDelegateGrantedEvent({
            delegate: VALID_DELEGATE,
            delegator: VALID_DELEGATOR,
            amount: maxUint256 + 1n,
          } as never),
        /amount|overflow|max|range/i,
      );
    });

    it('rejects a negative block number', () => {
      expectValidationError(
        () =>
          decodeDelegateGrantedEvent({
            delegate: VALID_DELEGATE,
            delegator: VALID_DELEGATOR,
            amount: 1n,
            blockNumber: -1n,
          } as never),
        /block.?number|negative|range/i,
      );
    });
  });

  describe('oversized inputs', () => {
    it('rejects an oversized raw payload', () => {
      const oversized = '0x' + 'a'.repeat(1024 * 1024);
      expectValidationError(
        () => decodeDelegateGrantedEvent({ raw: oversized } as never),
        /size|length|oversized|too large|max/i,
      );
    });

    it('rejects an oversized delegate address', () => {
      expectValidationError(
        () =>
          decodeDelegateGrantedEvent({
            delegate: '0x' + 'a'.repeat(200),
            delegator: VALID_DELEGATOR,
            amount: 1n,
          } as never),
        /address|size|length|oversized|max/i,
      );
    });
  });

  describe('duplicate inputs', () => {
    it('rejects duplicate delegate/delegator pairs in a batch', () => {
      expectValidationError(
        () =>
          decodeDelegateGrantedEvent({
            events: [
              {
                delegate: VALID_DELEGATE,
                delegator: VALID_DELEGATOR,
                amount: 1n,
              },
              {
                delegate: VALID_DELEGATE,
                delegator: VALID_DELEGATOR,
                amount: 2n,
              },
            ],
          } as never),
        /duplicate|unique/i,
      );
    });
  });

  describe('fail-fast behaviour', () => {
    it('throws synchronously before any external I/O', () => {
      const fetchSpy = vi.spyOn(globalThis, 'fetch' as never).mockImplementation(
        (() => {
          throw new Error('fetch should not be called for invalid input');
        }) as never,
      );

      expect(() =>
        decodeDelegateGrantedEvent({
          delegate: '',
          delegator: VALID_DELEGATOR,
          amount: 1n,
        } as never),
      ).toThrow();
      expect(fetchSpy).not.toHaveBeenCalled();
    });

    it('produces deterministic error codes across repeated invalid calls', () => {
      const first = captureThrow(() =>
        decodeDelegateGrantedEvent({
          delegate: VALID_DELEGATE,
          delegator: VALID_DELEGATOR,
          amount: 0n,
        } as never),
      );
      const second = captureThrow(() =>
        decodeDelegateGrantedEvent({
          delegate: VALID_DELEGATE,
          delegator: VALID_DELEGATOR,
          amount: 0n,
        } as never),
      );

      expect(getErrorCode(first)).toBeDefined();
      expect(getErrorCode(first)).toBe(getErrorCode(second));
      expect(getErrorMessage(first)).toBe(getErrorMessage(second));
    });
  });
});

// ---------------------------------------------------------------------------
// decodeDelegateRevokedEvent()
// ---------------------------------------------------------------------------

describe('decodeDelegateRevokedEvent()', () => {
  describe('empty inputs', () => {
    it('rejects an empty delegate address', () => {
      expectValidationError(
        () =>
          decodeDelegateRevokedEvent({
            delegate: '',
            delegator: VALID_DELEGATOR,
          } as never),
        /delegate|empty|required/i,
      );
    });

    it('rejects an empty delegator address', () => {
      expectValidationError(
        () =>
          decodeDelegateRevokedEvent({
            delegate: VALID_DELEGATE,
            delegator: '',
          } as never),
        /delegator|empty|required/i,
      );
    });

    it('rejects an empty raw log payload', () => {
      expectValidationError(
        () => decodeDelegateRevokedEvent({ raw: '' } as never),
        /raw|empty|required/i,
      );
    });
  });

  describe('malformed inputs', () => {
    it('rejects a non-hex delegate address', () => {
      expectValidationError(
        () =>
          decodeDelegateRevokedEvent({
            delegate: 'not-an-address',
            delegator: VALID_DELEGATOR,
          } as never),
        /address|hex|malformed|invalid/i,
      );
    });

    it('rejects a delegate address with an invalid length', () => {
      expectValidationError(
        () =>
          decodeDelegateRevokedEvent({
            delegate: '0x1234',
            delegator: VALID_DELEGATOR,
          } as never),
        /address|length|malformed|invalid/i,
      );
    });

    it('rejects a non-hex delegator address', () => {
      expectValidationError(
        () =>
          decodeDelegateRevokedEvent({
            delegate: VALID_DELEGATE,
            delegator: '0xZZZZ',
          } as never),
        /address|hex|malformed|invalid/i,
      );
    });

    it('rejects a null argument', () => {
      expectValidationError(
        () => decodeDelegateRevokedEvent(null as never),
        /null|empty|invalid/i,
      );
    });

    it('rejects an undefined argument', () => {
      expectValidationError(
        () => decodeDelegateRevokedEvent(undefined as never),
        /undefined|empty|invalid/i,
      );
    });
  });

  describe('boundary inputs', () => {
    it('rejects a negative block number', () => {
      expectValidationError(
        () =>
          decodeDelegateRevokedEvent({
            delegate: VALID_DELEGATE,
            delegator: VALID_DELEGATOR,
            blockNumber: -1n,
          } as never),
        /block.?number|negative|range/i,
      );
    });

    it('rejects a zero block number', () => {
      expectValidationError(
        () =>
          decodeDelegateRevokedEvent({
            delegate: VALID_DELEGATE,
            delegator: VALID_DELEGATOR,
            blockNumber: 0n,
          } as never),
        /block.?number|zero|range/i,
      );
    });

    it('rejects a negative log index', () => {
      expectValidationError(
        () =>
          decodeDelegateRevokedEvent({
            delegate: VALID_DELEGATE,
            delegator: VALID_DELEGATOR,
            blockNumber: VALID_BLOCK_NUMBER,
            logIndex: -1,
          } as never),
        /log.?index|negative|range/i,
      );
    });
  });

  describe('oversized inputs', () => {
    it('rejects an oversized raw payload', () => {
      const oversized = '0x' + 'a'.repeat(1024 * 1024);
      expectValidationError(
        () => decodeDelegateRevokedEvent({ raw: oversized } as never),
        /size|length|oversized|too large|max/i,
      );
    });

    it('rejects an oversized delegate address', () => {
      expectValidationError(
        () =>
          decodeDelegateRevokedEvent({
            delegate: '0x' + 'a'.repeat(200),
            delegator: VALID_DELEGATOR,
          } as never),
        /address|size|length|oversized|max/i,
      );
    });
  });

  describe('duplicate inputs', () => {
    it('rejects duplicate delegate/delegator pairs in a batch', () => {
      expectValidationError(
        () =>
          decodeDelegateRevokedEvent({
            events: [
              {
                delegate: VALID_DELEGATE,
                delegator: VALID_DELEGATOR,
              },
              {
                delegate: VALID_DELEGATE,
                delegator: VALID_DELEGATOR,
              },
            ],
          } as never),
        /duplicate|unique/i,
      );
    });
  });

  describe('fail-fast behaviour', () => {
    it('throws synchronously before any external I/O', () => {
      const fetchSpy = vi.spyOn(globalThis, 'fetch' as never).mockImplementation(
        (() => {
          throw new Error('fetch should not be called for invalid input');
        }) as never,
      );

      expect(() =>
        decodeDelegateRevokedEvent({
          delegate: '',
          delegator: VALID_DELEGATOR,
        } as never),
      ).toThrow();
      expect(fetchSpy).not.toHaveBeenCalled();
    });

    it('produces deterministic error codes across repeated invalid calls', () => {
      const first = captureThrow(() =>
        decodeDelegateRevokedEvent({
          delegate: VALID_DELEGATE,
          delegator: VALID_DELEGATOR,
          blockNumber: -1n,
        } as never),
      );
      const second = captureThrow(() =>
        decodeDelegateRevokedEvent({
          delegate: VALID_DELEGATE,
          delegator: VALID_DELEGATOR,
          blockNumber: -1n,
        } as never),
      );

      expect(getErrorCode(first)).toBeDefined();
      expect(getErrorCode(first)).toBe(getErrorCode(second));
      expect(getErrorMessage(first)).toBe(getErrorMessage(second));
    });
  });
});

// ---------------------------------------------------------------------------
// decodeCancelledEvent()
// ---------------------------------------------------------------------------

describe('decodeCancelledEvent()', () => {
  describe('empty inputs', () => {
    it('rejects an empty order id', () => {
      expectValidationError(
        () =>
          decodeCancelledEvent({
            orderId: '',
            account: VALID_ADDRESS,
          } as never),
        /order.?id|empty|required/i,
      );
    });

    it('rejects an empty account address', () => {
      expectValidationError(
        () =>
          decodeCancelledEvent({
            orderId: VALID_EVENT_ID,
            account: '',
          } as never),
        /account|empty|required/i,
      );
    });

    it('rejects an empty raw log payload', () => {
      expectValidationError(
        () => decodeCancelledEvent({ raw: '' } as never),
        /raw|empty|required/i,
      );
    });
  });

  describe('malformed inputs', () => {
    it('rejects a non-hex account address', () => {
      expectValidationError(
        () =>
          decodeCancelledEvent({
            orderId: VALID_EVENT_ID,
            account: 'not-an-address',
          } as never),
        /address|hex|malformed|invalid/i,
      );
    });

    it('rejects an account address with an invalid length', () => {
      expectValidationError(
        () =>
          decodeCancelledEvent({
            orderId: VALID_EVENT_ID,
            account: '0x1234',
          } as never),
        /address|length|malformed|invalid/i,
      );
    });

    it('rejects a non-string order id', () => {
      expectValidationError(
        () =>
          decodeCancelledEvent({
            orderId: 12345 as never,
            account: VALID_ADDRESS,
          } as never),
        /order.?id|type|malformed|invalid/i,
      );
    });

    it('rejects a null argument', () => {
      expectValidationError(
        () => decodeCancelledEvent(null as never),
        /null|empty|invalid/i,
      );
    });

    it('rejects an undefined argument', () => {
      expectValidationError(
        () => decodeCancelledEvent(undefined as never),
        /undefined|empty|invalid/i,
      );
    });
  });

  describe('boundary inputs', () => {
    it('rejects a negative block number', () => {
      expectValidationError(
        () =>
          decodeCancelledEvent({
            orderId: VALID_EVENT_ID,
            account: VALID_ADDRESS,
            blockNumber: -1n,
          } as never),
        /block.?number|negative|range/i,
      );
    });

    it('rejects a zero block number', () => {
      expectValidationError(
        () =>
          decodeCancelledEvent({
            orderId: VALID_EVENT_ID,
            account: VALID_ADDRESS,
            blockNumber: 0n,
          } as never),
        /block.?number|zero|range/i,
      );
    });

    it('rejects a negative log index', () => {
      expectValidationError(
        () =>
          decodeCancelledEvent({
            orderId: VALID_EVENT_ID,
            account: VALID_ADDRESS,
            blockNumber: VALID_BLOCK_NUMBER,
            logIndex: -1,
          } as never),
        /log.?index|negative|range/i,
      );
    });

    it('rejects a non-integer log index', () => {
      expectValidationError(
        () =>
          decodeCancelledEvent({
            orderId: VALID_EVENT_ID,
            account: VALID_ADDRESS,
            blockNumber: VALID_BLOCK_NUMBER,
            logIndex: 2.5,
          } as never),
        /log.?index|integer|range/i,
      );
    });
  });

  describe('oversized inputs', () => {
    it('rejects an oversized raw payload', () => {
      const oversized = '0x' + 'a'.repeat(1024 * 1024);
      expectValidationError(
        () => decodeCancelledEvent({ raw: oversized } as never),
        /size|length|oversized|too large|max/i,
      );
    });

    it('rejects an oversized order id', () => {
      expectValidationError(
        () =>
          decodeCancelledEvent({
            orderId: 'o'.repeat(1024),
            account: VALID_ADDRESS,
          } as never),
        /order.?id|size|length|oversized|max/i,
      );
    });
  });

  describe('duplicate inputs', () => {
    it('rejects duplicate order ids in a batch', () => {
      expectValidationError(
        () =>
          decodeCancelledEvent({
            events: [
              {
                orderId: VALID_EVENT_ID,
                account: VALID_ADDRESS,
              },
              {
                orderId: VALID_EVENT_ID,
                account: VALID_ADDRESS,
              },
            ],
          } as never),
        /duplicate|unique/i,
      );
    });
  });

  describe('fail-fast behaviour', () => {
    it('throws synchronously before any external I/O', () => {
      const fetchSpy = vi.spyOn(globalThis, 'fetch' as never).mockImplementation(
        (() => {
          throw new Error('fetch should not be called for invalid input');
        }) as never,
      );

      expect(() =>
        decodeCancelledEvent({
          orderId: '',
          account: VALID_ADDRESS,
        } as never),
      ).toThrow();
      expect(fetchSpy).not.toHaveBeenCalled();
    });

    it('produces deterministic error codes across repeated invalid calls', () => {
      const first = captureThrow(() =>
        decodeCancelledEvent({
          orderId: VALID_EVENT_ID,
          account: VALID_ADDRESS,
          blockNumber: -1n,
        } as never),
      );
      const second = captureThrow(() =>
        decodeCancelledEvent({
          orderId: VALID_EVENT_ID,
          account: VALID_ADDRESS,
          blockNumber: -1n,
        } as never),
      );

      expect(getErrorCode(first)).toBeDefined();
      expect(getErrorCode(first)).toBe(getErrorCode(second));
      expect(getErrorMessage(first)).toBe(getErrorMessage(second));
    });
  });
});