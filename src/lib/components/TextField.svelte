<script lang="ts">
	import type { HTMLInputAttributes } from 'svelte/elements';

	interface Props extends Omit<HTMLInputAttributes, 'value'> {
		label: string;
		value: string;
		error?: string | undefined;
		hint?: string | undefined;
	}
	let { label, value = $bindable(), error, hint, id, required, ...rest }: Props = $props();
	const uid = $props.id();
	const inputId = $derived(id ?? `f-${uid}`);
</script>

<div class="field">
	<label for={inputId}>
		{label}{#if required}<span class="req" aria-hidden="true"> *</span>{/if}
	</label>
	<input
		id={inputId}
		bind:value
		{required}
		aria-invalid={error ? 'true' : undefined}
		aria-describedby={error || hint ? `${inputId}-msg` : undefined}
		{...rest}
	/>
	{#if error}
		<p class="msg error" id="{inputId}-msg">{error}</p>
	{:else if hint}
		<p class="msg" id="{inputId}-msg">{hint}</p>
	{/if}
</div>

<style>
	.field {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
		min-width: 0;
	}
	label {
		font-size: var(--text-sm);
		font-weight: var(--weight-medium);
		color: var(--gray-700);
	}
	.req {
		color: var(--danger-600);
	}
	input {
		height: var(--control-height);
		padding: 0 var(--space-3);
		border: 1px solid var(--color-border-strong);
		border-radius: var(--radius-md);
		background: var(--color-surface);
		transition: border-color var(--duration-fast) var(--ease);
	}
	input:hover {
		border-color: var(--gray-400);
	}
	input:focus {
		outline: none;
		border-color: var(--color-focus);
		box-shadow: 0 0 0 3px rgb(47 155 111 / 0.18);
	}
	input[aria-invalid='true'] {
		border-color: var(--danger-600);
	}
	.msg {
		font-size: var(--text-xs);
		color: var(--color-text-muted);
	}
	.msg.error {
		color: var(--danger-600);
	}
</style>
