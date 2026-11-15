import { call } from '#lib/services/ipc.ts';
import type { CashEntry, CashEntryInput, Category, EntryType } from '#lib/types/api.ts';

export const listCategories = (entryType: EntryType, from: string | null = null, to: string | null = null) =>
	call<Category[]>('list_categories', { entryType, from, to });
export const createCategory = (entryType: EntryType, name: string) => call<Category>('create_category', { entryType, name });
export const createCashEntry = (input: CashEntryInput) => call<CashEntry>('create_cash_entry', { input });
export const listCashEntries = (entryType: EntryType, categoryId: string | null, from: string | null, to: string | null) =>
	call<CashEntry[]>('list_cash_entries', { entryType, categoryId, from, to });
export const cancelCashEntry = (id: string, reason: string) => call<CashEntry>('cancel_cash_entry', { id, reason });
