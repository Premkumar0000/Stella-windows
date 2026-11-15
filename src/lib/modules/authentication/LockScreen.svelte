<script lang="ts">
	import Logo from '#lib/components/Logo.svelte';
	import TextField from '#lib/components/TextField.svelte';
	import Button from '#lib/components/Button.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import { app } from '#lib/stores/session.svelte.ts';
	import { logout, unlock } from './api';

	let secret = $state('');
	let busy = $state(false);
	let error = $state<string | null>(null);
	const user = $derived(app.session?.user);

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		error = null;
		try {
			app.setSession(await unlock(secret));
		} catch (err) {
			error = errorMessage(err);
		} finally {
			secret = '';
			busy = false;
		}
	}

	async function signOut() {
		await logout();
		app.setSession(null);
	}
</script>

<div class="lock">
	<form class="box" onsubmit={submit} novalidate>
		<Logo variant="mark" height={48} />
		<div>
			<h1>Stella is locked</h1>
			<p class="sub">Signed in as {user?.displayName}. Enter your {user?.hasPin ? 'PIN or password' : 'password'}.</p>
		</div>
		{#if error}<Alert tone="danger">{error}</Alert>{/if}
		<!-- svelte-ignore a11y_autofocus -->
		<TextField
			label={user?.hasPin ? 'PIN or password' : 'Password'}
			type="password"
			bind:value={secret}
			autocomplete="current-password"
			autofocus
		/>
		<Button type="submit" full loading={busy} disabled={!secret}>Unlock</Button>
		<Button variant="ghost" full onclick={signOut}>Sign in as someone else</Button>
	</form>
</div>

<style>
	.lock {
		height: 100%;
		display: grid;
		place-items: center;
		background: var(--green-900);
	}
	.box {
		width: 380px;
		background: var(--color-surface);
		border-radius: var(--radius-lg);
		padding: var(--space-8);
		display: grid;
		gap: var(--space-4);
		box-shadow: var(--shadow-lg);
	}
	.sub {
		color: var(--color-text-muted);
		margin-top: var(--space-1);
	}
</style>
