import { describe, expect, it } from 'vitest';
import { formatIsoDate, formatPaise } from './money';

describe('formatPaise', () => {
	it('uses Indian digit grouping', () => {
		expect(formatPaise(0)).toBe('₹0.00');
		expect(formatPaise(99_999)).toBe('₹999.99');
		expect(formatPaise(100_000)).toBe('₹1,000.00');
		expect(formatPaise(1_234_567_890)).toBe('₹1,23,45,678.90');
	});

	it('formats negatives', () => {
		expect(formatPaise(-100_000)).toBe('-₹1,000.00');
	});

	it('rejects fractional paise', () => {
		expect(() => formatPaise(10.5)).toThrow();
	});
});

describe('formatIsoDate', () => {
	it('formats as day month year', () => {
		expect(formatIsoDate('2026-11-14')).toBe('14 Nov 2026');
	});
});
