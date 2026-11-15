import { describe, expect, it } from 'vitest';
import { code128, code128Svg } from './barcode';

describe('code128', () => {
	it('encodes with start, checksum and stop', () => {
		const w = code128('ABC123')!;
		// start + 6 chars + checksum = 8 symbols × 6 modules-groups, stop has 7 → 55 widths
		expect(w.length).toBe(8 * 6 + 7);
		// every symbol is 11 modules wide, stop is 13
		expect(w.reduce((a, b) => a + b, 0)).toBe(8 * 11 + 13);
	});
	it('rejects unsupported characters', () => {
		expect(code128('₹10')).toBeNull();
		expect(code128('')).toBeNull();
	});
	it('produces svg', () => {
		expect(code128Svg('8901234567890')).toContain('<rect');
	});
});
