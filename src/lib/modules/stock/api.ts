import { call } from '#lib/services/ipc.ts';
import type { Batch, ImportResult, Warehouse, WarehouseStock } from '#lib/types/api.ts';

export const listWarehouses = () => call<Warehouse[]>('list_warehouses');
export const createWarehouse = (name: string, address: string | null) => call<Warehouse>('create_warehouse', { name, address });
export const transferStock = (itemId: string, qty: number, from: string, to: string, date: string, batchId: string | null) =>
	call<void>('transfer_stock', { itemId, qty, from, to, date, batchId });
export const itemWarehouseStock = (itemId: string) => call<WarehouseStock[]>('item_warehouse_stock', { itemId });
export const itemBatches = (itemId: string) => call<Batch[]>('item_batches', { itemId });
export const importCsv = (kind: 'parties' | 'items') => call<ImportResult | null>('import_csv', { kind });
export const saveImportTemplate = (kind: 'parties' | 'items') => call<string | null>('save_import_template', { kind });
