<script lang="ts">
	import AuthLayout from '#lib/layouts/AuthLayout.svelte';
	import TextField from '#lib/components/TextField.svelte';
	import Button from '#lib/components/Button.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import { app } from '#lib/stores/session.svelte.ts';
	import { login } from './api';

	let username = $state('');
	let password = $state('');
	let busy = $state(false);
	let error = $state<string | null>(null);

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		error = null;
		try {
			app.setSession(await login(username, password));
			password = '';
		} catch (err) {
			error = errorMessage(err);
			password = '';
		} finally {
			busy = false;
		}
	}
</script>

<AuthLayout title="Sign in" subtitle="Welcome back. Sign in to open your books.">
	<form onsubmit={submit} novalidate>
		{#if error}<Alert tone="danger">{error}</Alert>{/if}
		<!-- svelte-ignore a11y_autofocus -->
		<TextField
			label="Username"
			bind:value={username}
			required
			autocomplete="username"
			autocapitalize="none"
			spellcheck={false}
			autofocus
		/>
		<TextField label="Password" type="password" bind:value={password} required autocomplete="current-password" />
		<Button type="submit" size="lg" full loading={busy} disabled={!username || !password}>Sign in</Button>
	</form>
</AuthLayout>

<style>
	form {
		display: grid;
		gap: var(--space-4);
	}
</style>
