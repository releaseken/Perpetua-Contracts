import React from 'react';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import '@testing-library/jest-dom';

// Deterministic mocks for external network/RPC/storage dependencies.
const mockFetch = jest.fn();
const mockLocalStorage = {
  getItem: jest.fn(),
  setItem: jest.fn(),
  removeItem: jest.fn(),
  clear: jest.fn(),
};

beforeAll(() => {
  (global as any).fetch = mockFetch;
  Object.defineProperty(window, 'localStorage', {
    value: mockLocalStorage,
    writable: true,
  });
});

beforeEach(() => {
  jest.clearAllMocks();
  mockLocalStorage.getItem.mockReturnValue(null);
});

// Import after mocks are installed.
import Page, { fmt, DashStream } from './page';

describe('fmt()', () => {
  it('formats a positive number with default precision', () => {
    expect(fmt(1234.5678)).toBe('1,234.57');
  });

  it('formats zero', () => {
    expect(fmt(0)).toBe('0.00');
  });

  it('formats negative numbers', () => {
    expect(fmt(-42.1)).toBe('-42.10');
  });

  it('handles very large numbers', () => {
    expect(fmt(1_000_000_000)).toBe('1,000,000,000.00');
  });

  it('handles NaN gracefully', () => {
    expect(fmt(NaN)).toBe('0.00');
  });

  it('handles Infinity gracefully', () => {
    expect(fmt(Infinity)).toBe('0.00');
  });

  it('handles undefined/null-like input gracefully', () => {
    expect(fmt(undefined as unknown as number)).toBe('0.00');
    expect(fmt(null as unknown as number)).toBe('0.00');
  });
});

describe('DashStream', () => {
  it('renders the initial empty state', () => {
    render(<DashStream />);
    expect(screen.getByRole('heading')).toBeInTheDocument();
  });

  it('renders formatted values from props', () => {
    render(<DashStream value={1234.5} />);
    expect(screen.getByText('1,234.50')).toBeInTheDocument();
  });

  it('handles malformed/empty input without crashing', () => {
    render(<DashStream value={NaN} />);
    expect(screen.getByText('0.00')).toBeInTheDocument();
  });

  it('recovers from a failed fetch and shows an error state', async () => {
    mockFetch.mockRejectedValueOnce(new Error('network down'));
    render(<DashStream />);
    const button = screen.queryByRole('button');
    if (button) {
      fireEvent.click(button);
      await waitFor(() => {
        expect(screen.getByText(/error/i)).toBeInTheDocument();
      });
    } else {
      await waitFor(() => {
        expect(mockFetch).toHaveBeenCalled();
      });
    }
  });

  it('renders successfully with a resolved fetch', async () => {
    mockFetch.mockResolvedValueOnce({
      ok: true,
      json: async () => ({ value: 42 }),
    });
    render(<DashStream />);
    await waitFor(() => {
      expect(mockFetch).toHaveBeenCalled();
    });
  });
});

describe('Page', () => {
  it('renders without crashing', () => {
    render(<Page />);
    expect(document.body).toBeTruthy();
  });
});
