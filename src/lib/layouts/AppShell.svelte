<script lang="ts">
	import type { Snippet } from 'svelte';
	import { page } from '$app/state';
	import Logo from '#lib/components/Logo.svelte';
	import Icon, { type IconName } from '#lib/components/Icon.svelte';
	import { app } from '#lib/stores/session.svelte.ts';
	import { lock, logout } from '#lib/modules/authentication/api.ts';
	import { goto } from '$app/navigation';
	import { modKey } from '#lib/services/platform.ts';
	import { listBusinesses, selectBusiness } from '#lib/modules/business/api.ts';
	import type { Business } from '#lib/types/api.ts';
	let bizOpen = $state(false);
	let businesses = $state<Business[]>([]);
	async function openBiz() {
		bizOpen = !bizOpen;
		if (bizOpen) businesses = await listBusinesses().catch(() => []);
	}
	async function switchTo(id: string) {
		bizOpen = false;
		const s = await selectBusiness(id);
		app.setSession(s);
		await goto('/');
		location.reload();
	}

	interface Props {
		children: Snippet;
	}
	let { children }: Props = $props();

	interface NavItem {
		label: string;
		icon: IconName;
		href?: string; // undefined = module not built yet
		perm?: string; // hidden when the user lacks this permission
	}
	const nav: NavItem[] = [
		{ label: 'Dashboard', icon: 'dashboard', href: '/', perm: 'dashboard.view' },
		{ label: 'Parties', icon: 'parties', href: '/parties', perm: 'parties.view' },
		{ label: 'Items', icon: 'items', href: '/items', perm: 'items.view' },
		{ label: 'Sales', icon: 'sales', href: '/sales', perm: 'sales.view' },
		{ label: 'Purchases', icon: 'purchases', href: '/purchases', perm: 'purchases.view' },
		{ label: 'Expenses', icon: 'expenses', href: '/expenses', perm: 'expenses.record' },
		{ label: 'Cash & Bank', icon: 'bank', href: '/cash-bank', perm: 'bank.view' },
		{ label: 'Reports', icon: 'reports', href: '/reports', perm: 'reports.view' },
		{ label: 'GST', icon: 'gst', href: '/gst', perm: 'gst.view' },
		{ label: 'Settings', icon: 'settings', href: '/settings' }
	];
	const visibleNav = $derived(nav.filter((n) => !n.perm || app.can(n.perm)));
	const isActive = (href: string) => (href === '/' ? page.url.pathname === '/' : page.url.pathname.startsWith(href));

	const session = $derived(app.session);
	const business = $derived(session?.business);
	const initials = $derived(
		(session?.user.displayName ?? '?')
			.split(/\s+/)
			.map((w: string) => w[0] ?? '')
			.join('')
			.slice(0, 2)
			.toUpperCase()
	);
	let menuOpen = $state(false);

	async function doLock() {
		menuOpen = false;
		await lock();
		await app.refresh();
	}

	async function doLogout() {
		menuOpen = false;
		await logout();
		app.setSession(null);
	}

	// Auto-lock after 5 minutes without keyboard or mouse activity.
	// (The Rust side also locks after 10 minutes, even if this timer is bypassed.)
	const IDLE_MS = 5 * 60 * 1000;
	$effect(() => {
		let timer = setTimeout(doLock, IDLE_MS);
		const reset = () => {
			clearTimeout(timer);
			timer = setTimeout(doLock, IDLE_MS);
		};
		const events = ['pointerdown', 'keydown', 'wheel'] as const;
		events.forEach((ev) => window.addEventListener(ev, reset, { passive: true }));
		return () => {
			clearTimeout(timer);
			events.forEach((ev) => window.removeEventListener(ev, reset));
		};
	});

	function onKeydown(e: KeyboardEvent) {
		if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'l') {
			e.preventDefault();
			void doLock();
		}
		if (e.key === 'Escape') {
			menuOpen = false;
			bizOpen = false;
		}
	}
</script>

<svelte:window onkeydown={onKeydown} />

<div class="shell">
	<aside class="sidebar">
		<div class="brand"><Logo height={36} /></div>
		<nav aria-label="Main">
			{#each visibleNav as item (item.label)}
				{#if item.href}
					<a href={item.href} class="nav-item" aria-current={isActive(item.href) ? 'page' : undefined}>
						<Icon name={item.icon} />
						<span>{item.label}</span>
					</a>
				{:else}
					<span class="nav-item disabled" aria-disabled="true" title="This module is not built yet">
						<Icon name={item.icon} />
						<span>{item.label}</span>
						<span class="soon">Soon</span>
					</span>
				{/if}
			{/each}
		</nav>
		<div class="local">
			<Icon name="shield" size={14} />
			<span>Data stays on this computer</span>
		</div>
	</aside>

	<div class="main">
		<header class="topbar">
			<div class="biz-wrap">
				<button class="biz" onclick={openBiz} aria-haspopup="menu" aria-expanded={bizOpen} title="Switch business">
					<span class="biz-icon"><Icon name="building" size={16} /></span>
					<div class="biz-text">
						<strong>{business?.name}</strong>
						<span class="meta">
							{business?.gstin ?? 'Not GST registered'}
							{#if business?.currentFyLabel}· FY {business.currentFyLabel}{/if}
						</span>
					</div>
					<Icon name="chevronDown" size={14} />
				</button>
				{#if bizOpen}
					<div class="menu left" role="menu">
						{#each businesses as b (b.id)}
							<button role="menuitem" onclick={() => switchTo(b.id)}>
								<Icon name="building" size={14} /> {b.name}{#if b.id === business?.id}<span class="cur">current</span>{/if}
							</button>
						{/each}
						{#if session?.user.isOwner}
							<button role="menuitem" onclick={() => { bizOpen = false; void goto('/businesses/new'); }}><Icon name="plus" size={14} /> Add another business</button>
						{/if}
					</div>
				{/if}
			</div>
			<div class="user">
				<button class="avatar-btn" aria-haspopup="menu" aria-expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)}>
					<span class="avatar">{initials}</span>
					<span class="user-name">{session?.user.displayName}</span>
					<Icon name="chevronDown" size={14} />
				</button>
				{#if menuOpen}
					<div class="menu" role="menu">
						<button role="menuitem" onclick={doLock}>
							<Icon name="lock" size={16} /> Lock <kbd>{modKey} L</kbd>
						</button>
						<button role="menuitem" onclick={doLogout}><Icon name="logout" size={16} /> Sign out</button>
					</div>
				{/if}
			</div>
		</header>
		<main class="content">
			{@render children()}
		</main>
	</div>
</div>

<style>
	.shell {
		display: grid;
		grid-template-columns: var(--sidebar-width) 1fr;
		height: 100%;
	}
	.sidebar {
		background: var(--color-surface);
		border-right: 1px solid var(--color-border);
		display: flex;
		flex-direction: column;
		min-height: 0;
	}
	.brand {
		height: var(--topbar-height);
		display: flex;
		align-items: center;
		padding: 0 var(--space-5);
		border-bottom: 1px solid var(--color-border);
	}
	nav {
		flex: 1;
		overflow-y: auto;
		padding: var(--space-4) var(--space-3);
		display: flex;
		flex-direction: column;
		gap: 2px;
	}
	.nav-item {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		height: 38px;
		padding: 0 var(--space-3);
		border-radius: var(--radius-md);
		color: var(--gray-700);
		text-decoration: none;
		font-weight: var(--weight-medium);
	}
	a.nav-item:hover {
		background: var(--gray-50);
	}
	a.nav-item[aria-current='page'] {
		background: var(--lime-200);
		color: var(--green-900);
		font-weight: var(--weight-semibold);
	}
	.nav-item.disabled {
		color: var(--gray-400);
		cursor: default;
	}
	.soon {
		margin-left: auto;
		font-size: 10px;
		font-weight: var(--weight-semibold);
		text-transform: uppercase;
		letter-spacing: 0.04em;
		color: var(--gray-400);
		border: 1px solid var(--gray-200);
		border-radius: var(--radius-full);
		padding: 0 6px;
	}
	.local {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		padding: var(--space-4) var(--space-5);
		border-top: 1px solid var(--color-border);
		font-size: var(--text-xs);
		color: var(--green-700);
	}
	.main {
		display: flex;
		flex-direction: column;
		min-width: 0;
		min-height: 0;
	}
	.topbar {
		height: var(--topbar-height);
		flex: none;
		background: var(--color-surface);
		border-bottom: 1px solid var(--color-border);
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: 0 var(--space-8);
	}
	.biz-wrap {
		position: relative;
		min-width: 0;
	}
	.biz {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		min-width: 0;
		border: 1px solid transparent;
		background: none;
		padding: 4px 8px 4px 4px;
		border-radius: var(--radius-md);
		cursor: pointer;
		text-align: left;
	}
	.biz:hover {
		border-color: var(--color-border);
		background: var(--gray-50);
	}
	.menu.left {
		left: 0;
		right: auto;
		min-width: 260px;
	}
	.cur {
		margin-left: auto;
		font-size: var(--text-xs);
		color: var(--color-text-subtle);
	}
	.biz-icon {
		display: inline-flex;
		padding: 7px;
		border-radius: var(--radius-md);
		background: var(--green-900);
		color: var(--lime-200);
	}
	.biz-text {
		display: flex;
		flex-direction: column;
		line-height: 1.25;
		min-width: 0;
	}
	.biz-text strong {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.meta {
		font-size: var(--text-xs);
		color: var(--color-text-muted);
		font-family: var(--font-mono);
	}
	.user {
		position: relative;
	}
	.avatar-btn {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		background: none;
		border: 1px solid transparent;
		border-radius: var(--radius-md);
		padding: 4px 8px 4px 4px;
		cursor: pointer;
	}
	.avatar-btn:hover {
		background: var(--gray-50);
		border-color: var(--color-border);
	}
	.avatar {
		width: 30px;
		height: 30px;
		border-radius: 50%;
		background: var(--green-900);
		color: var(--lime-200);
		display: grid;
		place-items: center;
		font-size: var(--text-xs);
		font-weight: var(--weight-bold);
	}
	.user-name {
		font-weight: var(--weight-medium);
	}
	.menu {
		position: absolute;
		right: 0;
		top: calc(100% + 6px);
		min-width: 200px;
		background: var(--color-surface);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-md);
		box-shadow: var(--shadow-lg);
		padding: var(--space-1);
		z-index: 10;
	}
	.menu button {
		width: 100%;
		display: flex;
		align-items: center;
		gap: var(--space-2);
		padding: var(--space-2) var(--space-3);
		border: 0;
		background: none;
		border-radius: var(--radius-sm);
		cursor: pointer;
		text-align: left;
	}
	.menu button:hover {
		background: var(--gray-50);
	}
	kbd {
		margin-left: auto;
		font-family: var(--font-sans);
		font-size: var(--text-xs);
		color: var(--color-text-subtle);
	}
	.content {
		flex: 1;
		overflow: auto;
		padding: var(--space-8) var(--space-8) var(--space-10);
	}
	@media print {
		.shell {
			display: block;
		}
		.sidebar,
		.topbar {
			display: none;
		}
		.content {
			padding: 0;
			overflow: visible;
		}
	}
</style>
