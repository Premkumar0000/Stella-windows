// Converting what people type into the integer units Rust expects. Parsing only — no arithmetic
// on money happens in the UI. Returns null when the text is not a valid number.

function parseScaled(text: string, decimals: number): number | null {
	const t = text.replace(/[,\s₹]/g, '');
	if (t === '') return 0;
	const re = new RegExp(`^(\\d{1,13})(?:\\.(\\d{0,${decimals}}))?$`);
	const m = re.exec(t);
	if (!m) return null;
	const whole = m[1] ?? '0';
	const frac = (m[2] ?? '').padEnd(decimals, '0');
	const value = Number(whole + frac);
	return Number.isSafeInteger(value) ? value : null;
}

/** "1,234.5" → 123450 paise */
export const parseRupees = (text: string) => parseScaled(text, 2);
/** "1.5" → 1500 thousandths */
export const parseQty = (text: string) => parseScaled(text, 3);
/** "18" → 1800 hundredths of a percent; max 100% */
export function parsePercent(text: string): number | null {
	const v = parseScaled(text, 2);
	return v === null || v > 10_000 ? null : v;
}

function formatScaled(value: number, decimals: number, trim: boolean): string {
	const neg = value < 0;
	const abs = Math.abs(value);
	const scale = 10 ** decimals;
	const whole = Math.trunc(abs / scale);
	let frac = String(abs % scale).padStart(decimals, '0');
	if (trim) frac = frac.replace(/0+$/, '');
	return `${neg ? '-' : ''}${whole}${frac ? '.' + frac : ''}`;
}

/** 123450 → "1234.50" (for editing) */
export const rupeesText = (paise: number) => formatScaled(paise, 2, false);
/** 1500 → "1.5" */
export const qtyText = (thousandths: number) => formatScaled(thousandths, 3, true);
/** 1800 → "18" */
export const percentText = (bp: number) => formatScaled(bp, 2, true);
