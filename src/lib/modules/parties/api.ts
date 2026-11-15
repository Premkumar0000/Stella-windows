import { call } from '#lib/services/ipc.ts';
import type { Party, PartyInput, PartyRow, PartyTxn } from '#lib/types/api.ts';

export const listParties = (search = '', offset = 0, limit = 50) => call<PartyRow[]>('list_parties', { search, offset, limit });
export const getParty = (id: string) => call<Party>('get_party', { id });
export const partyTransactions = (id: string) => call<PartyTxn[]>('party_transactions', { id });
export const createParty = (input: PartyInput) => call<Party>('create_party', { input });
export const updateParty = (id: string, input: PartyInput) => call<Party>('update_party', { id, input });
