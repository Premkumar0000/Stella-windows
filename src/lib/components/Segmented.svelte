<script lang="ts" generics="T extends string">
	interface Props {
		value: T;
		options: { value: T; label: string }[];
		label: string;
		onchange?: (v: T) => void;
	}
	let { value = $bindable(), options, label, onchange }: Props = $props();
</script>

<div class="seg" role="radiogroup" aria-label={label}>
	{#each options as o (o.value)}
		<button
			type="button"
			role="radio"
			aria-checked={value === o.value}
			class:on={value === o.value}
			onclick={() => {
				value = o.value;
				onchange?.(o.value);
			}}>{o.label}</button
		>
	{/each}
</div>

<style>
	.seg {
		display: inline-flex;
		background: var(--gray-100);
		border-radius: var(--radius-md);
		padding: 3px;
		gap: 2px;
	}
	button {
		border: 0;
		background: none;
		padding: 4px 12px;
		border-radius: var(--radius-sm);
		font-size: var(--text-sm);
		font-weight: var(--weight-medium);
		color: var(--color-text-muted);
		cursor: pointer;
	}
	button.on {
		background: var(--color-surface);
		color: var(--green-900);
		box-shadow: var(--shadow-sm);
	}
</style>
