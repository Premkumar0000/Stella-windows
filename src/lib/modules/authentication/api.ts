import { call } from '#lib/services/ipc.ts';
import type { Session } from '#lib/types/api.ts';

export const createOwner = (username: string, displayName: string, password: string) =>
	call<Session>('create_owner', { username, displayName, password });

export const login = (username: string, password: string) => call<Session>('login', { username, password });

export const logout = () => call<void>('logout');

export const lock = () => call<void>('lock');

export const unlock = (secret: string) => call<Session>('unlock', { secret });
