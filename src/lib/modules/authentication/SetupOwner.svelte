<script lang="ts">
	import AuthLayout from '#lib/layouts/AuthLayout.svelte';
	import TextField from '#lib/components/TextField.svelte';
	import Button from '#lib/components/Button.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import { app } from '#lib/stores/session.svelte.ts';
	import { createOwner } from './api';

	let displayName = $state('');
	let username = $state('');
	let password = $state('');
	let confirm = $state('');
	let busy = $state(false);
	let error = $state<string | null>(null);

	const mismatch = $derived(confirm.length > 0 && confirm !== password);

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		if (mismatch) return;
		busy = true;
		error = null;
		try {
			app.setSession(await createOwner(username, displayName, password));
			password = '';
			confirm = '';
		} catch (err) {
			error = errorMessage(err);
		} finally {
			busy = false;
		}
	}
</script>

<AuthLayout title="Create the owner account" subtitle="This account controls Stella on this computer. You can add staff later.">
	<form onsubmit={submit} novalidate>
		{#if error}<Alert tone="danger">{error}</Alert>{/if}
		<TextField label="Your name" bind:value={displayName} required autocomplete="name" maxlength={80} />
		<TextField
			label="Username"
			bind:value={username}
			required
			autocomplete="username"
			autocapitalize="none"
			spellcheck={false}
			maxlength={32}
			hint="Letters, numbers, dot, dash or underscore"
		/>
		<TextField
			label="Password"
			type="password"
			bind:value={password}
			required
			autocomplete="new-password"
			maxlength={128}
			hint="At least 8 characters"
		/>
		<TextField
			label="Confirm password"
			type="password"
			bind:value={confirm}
			required
			autocomplete="new-password"
			maxlength={128}
			error={mismatch ? 'Passwords do not match' : undefined}
		/>
		<Alert tone="warning" title="Keep this password safe">
			Stella never sends your password anywhere, so it cannot be reset online. Account recovery is set up in a
			later step.
		</Alert>
		<Button type="submit" size="lg" full loading={busy} disabled={!displayName || !username || !password || mismatch}>
			Create account
		</Button>
	</form>
</AuthLayout>

<style>
	form {
		display: grid;
		gap: var(--space-4);
	}
</style>
