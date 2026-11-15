import { describe, expect, it } from 'vitest';
import { parsePercent, parseQty, parseRupees, percentText, qtyText, rupeesText } from './input';

describe('input parsing', () => {
	it('parses rupees to paise exactly', () => {
		expect(parseRupees('1,234.5')).toBe(123_450);
		expect(parseRupees('₹ 0.07')).toBe(7);
		expect(parseRupees('10')).toBe(1000);
		expect(parseRupees('')).toBe(0);
		expect(parseRupees('1.234')).toBeNull();
		expect(parseRupees('-5')).toBeNull();
		expect(parseRupees('abc')).toBeNull();
		// 0.1 + 0.2 style float traps never happen: digits are concatenated, not multiplied.
		expect(parseRupees('0.29')).toBe(29);
	});

	it('parses quantities and percents', () => {
		expect(parseQty('1.5')).toBe(1500);
		expect(parseQty('0.333')).toBe(333);
		expect(parseQty('1.2345')).toBeNull();
		expect(parsePercent('18')).toBe(1800);
		expect(parsePercent('0.25')).toBe(25);
		expect(parsePercent('101')).toBeNull();
	});

	it('formats back for editing', () => {
		expect(rupeesText(123_450)).toBe('1234.50');
		expect(qtyText(1500)).toBe('1.5');
		expect(qtyText(2000)).toBe('2');
		expect(percentText(1800)).toBe('18');
		expect(percentText(25)).toBe('0.25');
	});
});
