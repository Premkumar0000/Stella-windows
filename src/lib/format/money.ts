// Display-only formatting. Amounts arrive from Rust as integer paise; no arithmetic happens here.

const inr = new Intl.NumberFormat('en-IN', {
	style: 'currency',
	currency: 'INR',
	minimumFractionDigits: 2,
	maximumFractionDigits: 2
});

/** 1234567890 paise → "₹1,23,45,678.90" */
export function formatPaise(paise: number): string {
	if (!Number.isSafeInteger(paise)) throw new RangeError('Amount must be a whole number of paise');
	return inr.format(paise / 100);
}

const dateFmt = new Intl.DateTimeFormat('en-IN', { day: '2-digit', month: 'short', year: 'numeric' });

/** "2026-11-14" → "14 Nov 2026" */
export function formatIsoDate(iso: string): string {
	const [y, m, d] = iso.split('-').map(Number);
	if (!y || !m || !d) return iso;
	return dateFmt.format(new Date(y, m - 1, d));
}

/** Local date as ISO "YYYY-MM-DD". */
export function todayIso(): string {
	const d = new Date();
	const pad = (n: number) => String(n).padStart(2, '0');
	return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/** Thousandths → "1.5", with Indian grouping for the whole part. */
export function formatQty(thousandths: number): string {
	return new Intl.NumberFormat('en-IN', { maximumFractionDigits: 3 }).format(thousandths / 1000);
}

/** Hundredths of a percent → "18%" */
export function formatRate(bp: number): string {
	return `${new Intl.NumberFormat('en-IN', { maximumFractionDigits: 2 }).format(bp / 100)}%`;
}

/** Compact amount for chart axes: 150000000 paise → "₹15L" */
export function formatPaiseCompact(paise: number): string {
	const r = paise / 100;
	if (r >= 1e7) return `₹${+(r / 1e7).toFixed(1)}Cr`;
	if (r >= 1e5) return `₹${+(r / 1e5).toFixed(1)}L`;
	if (r >= 1e3) return `₹${+(r / 1e3).toFixed(1)}K`;
	return `₹${Math.round(r)}`;
}
