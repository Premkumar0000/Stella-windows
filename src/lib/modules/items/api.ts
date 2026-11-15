import { call } from '#lib/services/ipc.ts';
import type { Item, ItemInput, ItemRow, StockMove, Unit } from '#lib/types/api.ts';

export const listUnits = () => call<Unit[]>('list_units');
export const listItems = (search = '', lowOnly = false, offset = 0, limit = 50) => call<ItemRow[]>('list_items', { search, lowOnly, offset, limit });
export const getItem = (id: string) => call<Item>('get_item', { id });
export const itemMovements = (id: string) => call<StockMove[]>('item_movements', { id });
export const createItem = (input: ItemInput) => call<Item>('create_item', { input });
export const updateItem = (id: string, input: ItemInput) => call<Item>('update_item', { id, input });
export const adjustStock = (id: string, qty: number, date: string, note: string) =>
	call<Item>('adjust_stock', { id, qty, date, note });
