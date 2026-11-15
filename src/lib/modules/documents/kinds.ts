import type { DocType } from '#lib/types/api.ts';

export interface KindInfo {
	type: DocType;
	label: string;
	plural: string;
	side: 'sale' | 'purchase';
	partyLabel: string;
	/** Records money paid now and shows a balance. */
	payable: boolean;
	/** Changes stock and accounts. */
	posts: boolean;
	refLabel?: string;
	conversions: { to: DocType; label: string }[];
	printTitle: (gstRegistered: boolean) => string;
}

export const KINDS: Record<DocType, KindInfo> = {
	sale_invoice: {
		type: 'sale_invoice', label: 'Sale invoice', plural: 'Invoices', side: 'sale', partyLabel: 'Customer', payable: true, posts: true,
		refLabel: "Customer's PO no.", conversions: [{ to: 'sale_return', label: 'Sale return' }],
		printTitle: (g) => (g ? 'TAX INVOICE' : 'BILL OF SUPPLY')
	},
	estimate: {
		type: 'estimate', label: 'Estimate', plural: 'Estimates', side: 'sale', partyLabel: 'Customer', payable: false, posts: false,
		conversions: [{ to: 'sale_invoice', label: 'Convert to invoice' }, { to: 'sale_order', label: 'Convert to sale order' }],
		printTitle: () => 'ESTIMATE / QUOTATION'
	},
	sale_order: {
		type: 'sale_order', label: 'Sale order', plural: 'Sale orders', side: 'sale', partyLabel: 'Customer', payable: false, posts: false,
		refLabel: "Customer's PO no.", conversions: [{ to: 'sale_invoice', label: 'Convert to invoice' }],
		printTitle: () => 'SALE ORDER'
	},
	delivery_challan: {
		type: 'delivery_challan', label: 'Delivery challan', plural: 'Delivery challans', side: 'sale', partyLabel: 'Customer', payable: false, posts: false,
		conversions: [{ to: 'sale_invoice', label: 'Convert to invoice' }],
		printTitle: () => 'DELIVERY CHALLAN'
	},
	sale_return: {
		type: 'sale_return', label: 'Credit note', plural: 'Credit notes', side: 'sale', partyLabel: 'Customer', payable: false, posts: true,
		conversions: [], printTitle: () => 'CREDIT NOTE'
	},
	purchase_bill: {
		type: 'purchase_bill', label: 'Purchase bill', plural: 'Bills', side: 'purchase', partyLabel: 'Supplier', payable: true, posts: true,
		refLabel: "Supplier's bill no.", conversions: [{ to: 'purchase_return', label: 'Purchase return' }],
		printTitle: () => 'PURCHASE BILL'
	},
	purchase_order: {
		type: 'purchase_order', label: 'Purchase order', plural: 'Purchase orders', side: 'purchase', partyLabel: 'Supplier', payable: false, posts: false,
		conversions: [{ to: 'purchase_bill', label: 'Convert to bill' }],
		printTitle: () => 'PURCHASE ORDER'
	},
	purchase_return: {
		type: 'purchase_return', label: 'Debit note', plural: 'Debit notes', side: 'purchase', partyLabel: 'Supplier', payable: false, posts: true,
		conversions: [], printTitle: () => 'DEBIT NOTE'
	}
};

export const SALE_TABS: DocType[] = ['sale_invoice', 'estimate', 'sale_order', 'delivery_challan', 'sale_return'];
export const PURCHASE_TABS: DocType[] = ['purchase_bill', 'purchase_order', 'purchase_return'];
export const isDocType = (t: string | null): t is DocType => t !== null && t in KINDS;
