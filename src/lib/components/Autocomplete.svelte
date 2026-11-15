<script lang="ts" generics="T">
	import type { Snippet } from 'svelte';

	interface Props {
		label: string;
		placeholder?: string;
		text: string;
		search: (q: string) => Promise<T[]>;
		onpick: (item: T) => void;
		row: Snippet<[T]>;
		hideLabel?: boolean;
		footer?: Snippet<[string]>;
	}
	let { label, placeholder, text = $bindable(), search, onpick, row, hideLabel = false, footer }: Props = $props();

	let results = $state<T[]>([]);
	let open = $state(false);
	let active = $state(0);
	let seq = 0;
	const uid = $props.id();

	async function load() {
		const mine = ++seq;
		const r = await search(text).catch(() => [] as T[]);
		if (mine === seq) {
			results = r;
			active = 0;
		}
	}

	function pick(item: T) {
		onpick(item);
		open = false;
	}

	function onkeydown(e: KeyboardEvent) {
		if (!open && (e.key === 'ArrowDown' || e.key === 'Enter')) {
			open = true;
			void load();
			return;
		}
		if (e.key === 'ArrowDown') {
			e.preventDefault();
			active = Math.min(active + 1, results.length - 1);
		} else if (e.key === 'ArrowUp') {
			e.preventDefault();
			active = Math.max(active - 1, 0);
		} else if (e.key === 'Enter' && open && results[active] !== undefined) {
			e.preventDefault();
			pick(results[active] as T);
		} else if (e.key === 'Escape') {
			open = false;
		}
	}
</script>

<div class="ac">
	<label for="ac-{uid}" class:visually-hidden={hideLabel}>{label}</label>
	<input
		id="ac-{uid}"
		role="combobox"
		aria-expanded={open}
		aria-controls="ac-list-{uid}"
		aria-autocomplete="list"
		autocomplete="off"
		spellcheck={false}
		{placeholder}
		bind:value={text}
		oninput={() => {
			open = true;
			void load();
		}}
		onfocus={() => {
			open = true;
			void load();
		}}
		onblur={() => setTimeout(() => (open = false), 150)}
		{onkeydown}
	/>
	{#if open && (results.length > 0 || footer)}
		<ul id="ac-list-{uid}" role="listbox">
			{#each results as r, i (i)}
				<li role="option" aria-selected={i === active} class:active={i === active}>
					<button type="button" tabindex="-1" onmousedown={(e) => e.preventDefault()} onclick={() => pick(r)}>
						{@render row(r)}
					</button>
				</li>
			{/each}
			{#if footer}<li class="footer">{@render footer(text)}</li>{/if}
		</ul>
	{/if}
</div>

<style>
	.ac {
		position: relative;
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
	input {
		height: var(--control-height);
		padding: 0 var(--space-3);
		border: 1px solid var(--color-border-strong);
		border-radius: var(--radius-md);
		background: var(--color-surface);
		width: 100%;
	}
	input:focus {
		outline: none;
		border-color: var(--color-focus);
		box-shadow: 0 0 0 3px rgb(47 155 111 / 0.18);
	}
	ul {
		position: absolute;
		top: 100%;
		left: 0;
		right: 0;
		margin: 4px 0 0;
		padding: 4px;
		list-style: none;
		background: var(--color-surface);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-md);
		box-shadow: var(--shadow-lg);
		max-height: 280px;
		overflow-y: auto;
		z-index: 20;
		min-width: 280px;
	}
	li button {
		width: 100%;
		text-align: left;
		border: 0;
		background: none;
		padding: 6px 8px;
		border-radius: var(--radius-sm);
		cursor: pointer;
	}
	li.active button,
	li button:hover {
		background: var(--lime-100);
	}
	.footer {
		border-top: 1px solid var(--color-border);
		margin-top: 4px;
		padding-top: 4px;
	}
</style>
