import type { AppStatus, Session } from '#lib/types/api.ts';
import { call } from '#lib/services/ipc.ts';

/** App-wide state. The Rust side is the source of truth; this mirrors it for rendering. */
class AppStore {
	status = $state<AppStatus | null>(null);
	loadError = $state<string | null>(null);

	get session(): Session | null {
		return this.status?.session ?? null;
	}

	can(permission: string): boolean {
		return this.session?.permissions.includes(permission) ?? false;
	}

	async refresh(): Promise<void> {
		try {
			this.status = await call<AppStatus>('app_status');
			this.loadError = null;
		} catch (e) {
			this.loadError = e instanceof Error ? e.message : 'Stella could not start.';
		}
	}

	setSession(session: Session | null): void {
		if (this.status) this.status = { ...this.status, session, hasOwner: this.status.hasOwner || session !== null };
	}
}

export const app = new AppStore();
