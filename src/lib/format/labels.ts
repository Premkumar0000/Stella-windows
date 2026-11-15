import type { PaymentMode } from '#lib/types/api.ts';

export const PAYMENT_MODES: { value: PaymentMode; label: string }[] = [
	{ value: 'cash', label: 'Cash' },
	{ value: 'upi', label: 'UPI' },
	{ value: 'bank_transfer', label: 'Bank transfer' },
	{ value: 'cheque', label: 'Cheque' },
	{ value: 'card', label: 'Card' },
	{ value: 'other', label: 'Other' }
];

export const modeLabel = (m: string) => PAYMENT_MODES.find((x) => x.value === m)?.label ?? m;

export function txnLabel(kind: string): string {
	switch (kind) {
		case 'sale_invoice':
			return 'Sale';
		case 'sale_return':
			return 'Credit note';
		case 'purchase_bill':
			return 'Purchase';
		case 'purchase_return':
			return 'Debit note';
		case 'estimate':
			return 'Estimate';
		case 'sale_order':
			return 'Sale order';
		case 'purchase_order':
			return 'Purchase order';
		case 'delivery_challan':
			return 'Delivery challan';
		case 'payment_in':
			return 'Payment in';
		case 'payment_out':
			return 'Payment out';
		default:
			return kind;
	}
}

export const GST_RATES = [0, 25, 300, 500, 1200, 1800, 2800, 4000];
