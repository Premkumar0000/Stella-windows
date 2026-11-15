// Small reference lists that never change while the app runs; fetched once.
import { listStates } from '#lib/modules/business/api.ts';
import { listUnits } from '#lib/modules/items/api.ts';
import type { IndianState, Unit } from '#lib/types/api.ts';

let states: Promise<IndianState[]> | null = null;
let units: Promise<Unit[]> | null = null;

export const getStates = () => (states ??= listStates());
export const getUnits = () => (units ??= listUnits());
