import { invoke } from '@tauri-apps/api/core';
import type { ApiErrorShape } from '#lib/types/api.ts';

/** Error returned by a Stella command. `message` is always safe to show to the user. */
export class ApiError extends Error implements ApiErrorShape {
	readonly code: string;
	constructor(code: string, message: string) {
		super(message);
		this.name = 'ApiError';
		this.code = code;
	}
}

export function isTauri(): boolean {
	return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

function isErrorShape(e: unknown): e is ApiErrorShape {
	return typeof e === 'object' && e !== null && 'code' in e && 'message' in e;
}

/**
 * Calls a Rust command. All business rules and calculations run in Rust;
 * the UI only displays results.
 */
export async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
	if (!isTauri()) {
		throw new ApiError('not_desktop', 'Stella must be opened as the desktop app (npm run tauri dev).');
	}
	try {
		return await invoke<T>(command, args);
	} catch (e) {
		if (isErrorShape(e)) throw new ApiError(e.code, e.message);
		throw new ApiError('internal', 'Something went wrong. Please try again.');
	}
}

export function errorMessage(e: unknown): string {
	if (e instanceof ApiError) return e.message;
	return 'Something went wrong. Please try again.';
}
