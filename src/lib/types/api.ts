// Mirrors src-tauri/src/api.rs. Money values are integer paise.

export interface ApiErrorShape {
	code: string;
	message: string;
}

export interface User {
	id: string;
	username: string;
	displayName: string;
	isOwner: boolean;
	hasPin: boolean;
}

export type GstRegistration = 'regular' | 'composition' | 'unregistered';

export interface Business {
	id: string;
	name: string;
	gstin: string | null;
	gstRegistration: GstRegistration;
	stateCode: string;
	currentFyLabel: string | null;
}

export interface Session {
	user: User;
	business: Business | null;
	permissions: string[];
	locked: boolean;
}

export interface AppStatus {
	ready: boolean;
	error: ApiErrorShape | null;
	hasOwner: boolean;
	session: Session | null;
	schemaVersion: number;
	appVersion: string;
}

export interface IndianState {
	code: string;
	name: string;
}

export interface NewBusiness {
	name: string;
	legalName: string | null;
	gstRegistration: GstRegistration;
	gstin: string | null;
	stateCode: string;
	addressLine1: string | null;
	addressLine2: string | null;
	city: string | null;
	pincode: string | null;
	phone: string | null;
	email: string | null;
	fyStartMonth: number;
	booksStartDate: string;
}

export interface DashboardSummary {
	cashInHand: number | null;
	bankBalance: number | null;
	receivable: number | null;
	payable: number | null;
	bankAccountCount: number;
	stockValue: number | null;
	lowStockCount: number;
	salesThisMonth: number | null;
	salesLastMonth: number | null;
	receivedThisMonth: number | null;
}

export interface IntegrityReport {
	healthy: boolean;
	sqliteOk: boolean;
	foreignKeysOk: boolean;
	unbalancedEntries: number;
	auditChainOk: boolean;
}

// ---------- Business modules (mirror crates/stella-db) ----------

export type PartyType = 'customer' | 'supplier' | 'both';
export type GstTreatment = 'registered' | 'composition' | 'unregistered' | 'consumer' | 'overseas' | 'sez';

export interface PartyInput {
	name: string;
	partyType: PartyType;
	gstTreatment: GstTreatment;
	gstin: string | null;
	stateCode: string | null;
	phone: string | null;
	email: string | null;
	billingAddress: string | null;
	shippingAddress: string | null;
	creditLimit: number | null;
	creditDays: number | null;
	openingBalance: number;
	openingDate: string | null;
}

export interface PartyRow {
	id: string;
	name: string;
	partyType: PartyType;
	phone: string | null;
	gstin: string | null;
	balance: number;
}

export interface Party extends Omit<PartyInput, 'openingBalance' | 'openingDate'> {
	id: string;
	balance: number;
}

export interface PartyTxn {
	id: string;
	kind: string;
	number: string;
	date: string;
	amount: number;
	status: string;
}

export interface Unit {
	code: string;
	name: string;
}

export type ItemType = 'goods' | 'service';

export interface ItemInput {
	name: string;
	itemType: ItemType;
	code: string | null;
	barcode: string | null;
	hsnSac: string | null;
	unitCode: string;
	category: string | null;
	salePrice: number;
	salePriceIncludesTax: boolean;
	purchasePrice: number;
	purchasePriceIncludesTax: boolean;
	mrp: number | null;
	gstRate: number;
	cessRate: number;
	trackStock: boolean;
	trackBatches: boolean;
	lowStockQty: number | null;
	description: string | null;
	openingQty: number;
	openingRate: number;
	openingDate: string | null;
}

export interface ItemRow {
	id: string;
	name: string;
	itemType: ItemType;
	code: string | null;
	unitCode: string;
	salePrice: number;
	salePriceIncludesTax: boolean;
	purchasePrice?: number;
	gstRate: number;
	trackStock: boolean;
	trackBatches: boolean;
	stockQty: number;
	lowStockQty: number | null;
	isLow: boolean;
	barcode: string | null;
	hsnSac: string | null;
}

export interface Item extends Omit<ItemInput, 'openingQty' | 'openingRate' | 'openingDate' | 'purchasePrice' | 'purchasePriceIncludesTax'> {
	id: string;
	stockQty: number;
	purchasePrice?: number;
	purchasePriceIncludesTax?: boolean;
}

export interface StockMove {
	id: string;
	date: string;
	qty: number;
	sourceType: string;
	sourceId: string | null;
	note: string | null;
}

export type PaymentMode = 'cash' | 'upi' | 'bank_transfer' | 'cheque' | 'card' | 'other';

export type DocType =
	| 'sale_invoice'
	| 'sale_return'
	| 'estimate'
	| 'sale_order'
	| 'delivery_challan'
	| 'purchase_bill'
	| 'purchase_return'
	| 'purchase_order';

export interface DocLineInput {
	itemId: string | null;
	itemName: string;
	hsnSac: string | null;
	unitCode: string;
	qty: number;
	unitPrice: number;
	priceIncludesTax: boolean;
	discountPercent: number;
	gstRate: number;
	cessRate: number;
	isCharge?: boolean;
	batchNo?: string | null;
	expiryDate?: string | null;
}

export interface DocumentInput {
	partyId: string | null;
	partyName: string | null;
	placeOfSupply: string | null;
	docDate: string;
	dueDate: string | null;
	refNumber: string | null;
	sourceDocId: string | null;
	lines: DocLineInput[];
	extraDiscountPercent?: number;
	warehouseId?: string | null;
	roundOff: boolean;
	notes: string | null;
	received: { amount: number; mode: PaymentMode; bankAccountId: string | null; reference: string | null } | null;
}

export interface LineResult {
	discountAmount: number;
	taxable: number;
	cgst: number;
	sgst: number;
	utgst: number;
	igst: number;
	cess: number;
	total: number;
}

export interface Totals {
	gross: number;
	discount: number;
	taxable: number;
	cgst: number;
	sgst: number;
	utgst: number;
	igst: number;
	cess: number;
	subtotal: number;
	roundOff: number;
	grandTotal: number;
}

export interface Preview {
	supplyType: 'intra' | 'intra_ut' | 'inter';
	placeOfSupply: string;
	chargesGst: boolean;
	lines: LineResult[];
	totals: Totals;
}

export interface DocRow {
	id: string;
	docType: DocType;
	docNumber: string;
	refNumber: string | null;
	docDate: string;
	dueDate: string | null;
	partyId: string | null;
	partyName: string;
	grandTotal: number;
	paid: number;
	balance: number;
	status: 'issued' | 'cancelled';
	convertedTo: string | null;
}

export interface DocLine extends DocLineInput, LineResult {
	isCharge: boolean;
	batchNo: string | null;
	expiryDate: string | null;
}

export interface DocPayment {
	id: string;
	receiptNumber: string;
	paymentDate: string;
	mode: PaymentMode;
	reference: string | null;
	amount: number;
}

export interface LinkedDoc {
	id: string;
	docType: DocType;
	docNumber: string;
	grandTotal: number;
	status: string;
}

export interface Document {
	id: string;
	docType: DocType;
	docNumber: string;
	refNumber: string | null;
	docDate: string;
	dueDate: string | null;
	partyId: string | null;
	partyName: string;
	partyGstin: string | null;
	partyPhone: string | null;
	billingAddress: string | null;
	placeOfSupply: string;
	supplyType: 'intra' | 'intra_ut' | 'inter';
	notes: string | null;
	status: 'issued' | 'cancelled';
	cancelReason: string | null;
	totals: Totals;
	extraDiscount: number;
	warehouseId: string | null;
	amountInWords: string;
	lines: DocLine[];
	payments: DocPayment[];
	paid: number;
	balance: number;
	source: LinkedDoc | null;
	derived: LinkedDoc[];
}

export interface PaymentInput {
	partyId: string;
	paymentDate: string;
	amount: number;
	mode: PaymentMode;
	bankAccountId: string | null;
	reference: string | null;
	notes: string | null;
	allocations: { documentId: string; amount: number }[];
}

export interface PaymentRow {
	id: string;
	direction: 'in' | 'out';
	receiptNumber: string;
	paymentDate: string;
	partyId: string | null;
	partyName: string;
	amount: number;
	mode: PaymentMode;
	reference: string | null;
}

export interface MoneyAccount {
	accountId: string;
	kind: 'cash' | 'bank';
	name: string;
	bankName: string | null;
	accountNumberLast4: string | null;
	accountNumber: string | null;
	holderName: string | null;
	ifsc: string | null;
	upiId: string | null;
	balance?: number;
}

export interface BankAccountInput {
	displayName: string;
	bankName: string | null;
	accountNumber: string | null;
	ifsc: string | null;
	holderName: string | null;
	upiId: string | null;
	printOnInvoice: boolean;
	openingBalance: number;
	openingDate: string | null;
}

export interface TrendPoint {
	key: string;
	sales: number;
	received: number;
	invoices: number;
}

export interface RecentTxn {
	id: string;
	kind: string;
	number: string;
	date: string;
	partyName: string;
	amount: number;
	status: string;
}

export type EntryType = 'expense' | 'other_income';

export interface Category {
	id: string;
	name: string;
	total: number;
}

export interface CashEntryInput {
	entryType: EntryType;
	entryDate: string;
	categoryId: string;
	partyId: string | null;
	partyName: string | null;
	partyGstin: string | null;
	description: string | null;
	amount: number;
	amountIncludesTax: boolean;
	gstRate: number;
	mode: PaymentMode;
	bankAccountId: string | null;
	reference: string | null;
}

export interface CashEntry {
	id: string;
	entryType: EntryType;
	entryNumber: string;
	entryDate: string;
	categoryId: string;
	categoryName: string;
	partyName: string | null;
	description: string | null;
	taxable: number;
	tax: number;
	total: number;
	mode: PaymentMode;
	status: 'recorded' | 'cancelled';
}

export interface ReportColumn {
	key: string;
	label: string;
	kind: 'text' | 'money' | 'qty' | 'date' | 'percent';
}

export type Cell = string | number | null;

export interface Report {
	title: string;
	subtitle: string | null;
	columns: ReportColumn[];
	rows: Cell[][];
	totals: Cell[] | null;
	emphasis: number[];
	note: string | null;
}

export interface Gstr1 {
	b2b: Report;
	b2cl: Report;
	b2cs: Report;
	cdnr: Report;
	hsn: Report;
	docs: Report;
}

export interface ReportRequest {
	name: string;
	from: string | null;
	to: string | null;
	partyId: string | null;
	accountId?: string | null;
}

export interface BusinessProfile {
	id: string;
	name: string;
	legalName: string | null;
	gstRegistration: GstRegistration;
	gstin: string | null;
	stateCode: string;
	addressLine1: string | null;
	addressLine2: string | null;
	city: string | null;
	pincode: string | null;
	phone: string | null;
	email: string | null;
	fyStartMonth: number;
	booksStartDate: string;
}

export interface StaffUser {
	id: string;
	username: string;
	displayName: string;
	isOwner: boolean;
	status: 'active' | 'disabled';
	roleKey: string | null;
	roleName: string | null;
	lastLoginAt: string | null;
}

export interface RoleInfo {
	id: string;
	key: string | null;
	name: string;
	permissions: string[];
}

export interface BackupInfo {
	createdAt: string;
	schemaVersion: number;
	businesses: string[];
	parties: number;
	items: number;
	documents: number;
	sizeBytes: number;
}

export interface DemoSummary {
	parties: number;
	items: number;
	sales: number;
	purchases: number;
	payments: number;
	expenses: number;
}

export interface AccountRow {
	id: string;
	code: string;
	name: string;
	kind: string;
	group: string;
	balance: number;
}

export interface JournalLineInput {
	accountId: string;
	partyId: string | null;
	debit: number;
	credit: number;
}

export interface JournalRow {
	id: string;
	date: string;
	sourceType: string;
	narration: string | null;
	amount: number;
	lines: string;
}

export interface Cheque {
	paymentId: string;
	direction: 'in' | 'out';
	receiptNumber: string;
	partyName: string;
	amount: number;
	chequeNumber: string | null;
	chequeDate: string | null;
	status: 'open' | 'cleared' | 'bounced';
}

export interface Loan {
	accountId: string;
	name: string;
	lender: string;
	interestRate: number;
	startDate: string;
	outstanding: number;
	interestPaid: number;
}

export interface Warehouse {
	id: string;
	name: string;
	address: string | null;
	isDefault: boolean;
	itemCount: number;
	stockValue: number;
}

export interface WarehouseStock {
	warehouseId: string;
	warehouseName: string;
	qty: number;
}

export interface Batch {
	id: string;
	batchNo: string;
	expiryDate: string | null;
	qty: number;
}

export interface Overdue {
	documentId: string;
	docNumber: string;
	partyId: string | null;
	partyName: string;
	partyPhone: string | null;
	dueDate: string;
	daysOverdue: number;
	balance: number;
}

export interface ImportResult {
	created: number;
	errors: string[];
}
