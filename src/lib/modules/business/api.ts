import { call } from '#lib/services/ipc.ts';
import type { Business, IndianState, NewBusiness, Session } from '#lib/types/api.ts';

export const listStates = () => call<IndianState[]>('list_states');
export const listBusinesses = () => call<Business[]>('list_businesses');
export const createBusiness = (input: NewBusiness) => call<Session>('create_business', { input });
export const selectBusiness = (businessId: string) => call<Session>('select_business', { businessId });
