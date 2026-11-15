<script lang="ts">
	import type { Snippet } from 'svelte';
	import Logo from '#lib/components/Logo.svelte';
	import Icon from '#lib/components/Icon.svelte';

	interface Props {
		title: string;
		subtitle?: string;
		children: Snippet;
	}
	let { title, subtitle, children }: Props = $props();
</script>

<div class="auth">
	<aside class="brand">
		<div class="mark"><Logo variant="mark" height={60} /></div>
		<h2>Billing, GST, stock and accounts — on your computer.</h2>
		<ul>
			<li><Icon name="wifiOff" size={16} /> Works without internet</li>
			<li><Icon name="shield" size={16} /> Data encrypted on this computer</li>
			<li><Icon name="gst" size={16} /> Built for Indian GST</li>
		</ul>
	</aside>
	<main class="panel">
		<div class="form-wrap">
			<Logo height={40} />
			<header>
				<h1>{title}</h1>
				{#if subtitle}<p class="sub">{subtitle}</p>{/if}
			</header>
			{@render children()}
		</div>
	</main>
</div>

<style>
	.auth {
		display: grid;
		grid-template-columns: minmax(320px, 42%) 1fr;
		height: 100%;
	}
	.brand {
		background: var(--green-900);
		color: #fff;
		padding: var(--space-12);
		display: flex;
		flex-direction: column;
		justify-content: center;
		gap: var(--space-6);
	}
	.mark {
		background: #fff;
		width: 80px;
		height: 80px;
		border-radius: 12px;
		display: flex;
		align-items: center;
		justify-content: center;
		box-shadow: var(--shadow-lg);
	}
	.brand h2 {
		font-size: var(--text-2xl);
		line-height: 1.25;
		max-width: 22ch;
		font-weight: var(--weight-semibold);
	}
	ul {
		list-style: none;
		padding: 0;
		margin: 0;
		display: grid;
		gap: var(--space-3);
		color: var(--lime-200);
	}
	li {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}
	.panel {
		display: grid;
		place-items: center;
		padding: var(--space-8);
		background: var(--color-surface);
		overflow: auto;
	}
	.form-wrap > :global(img) {
		/* Left-aligned and never stretched by the column layout. */
		align-self: flex-start;
	}
	.form-wrap {
		width: 100%;
		max-width: 420px;
		display: flex;
		flex-direction: column;
		gap: var(--space-6);
	}
	header {
		display: grid;
		gap: var(--space-1);
	}
	.sub {
		color: var(--color-text-muted);
	}
	@media (max-width: 900px) {
		.auth {
			grid-template-columns: 1fr;
		}
		.brand {
			display: none;
		}
	}
</style>
