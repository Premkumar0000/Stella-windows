<script lang="ts">
	import { onMount } from 'svelte';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import Button from '#lib/components/Button.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import Badge from '#lib/components/Badge.svelte';
	import Modal from '#lib/components/Modal.svelte';
	import TextField from '#lib/components/TextField.svelte';
	import SelectField from '#lib/components/SelectField.svelte';
	import { errorMessage } from '#lib/services/ipc.ts';
	import { formatIsoDate } from '#lib/format/money.ts';
	import { app } from '#lib/stores/session.svelte.ts';
	import { getStates } from '#lib/stores/reference.ts';
	import { listMoneyAccounts } from '#lib/modules/banking/api.ts';
	import { verifyData } from '#lib/modules/dashboard/api.ts';
	import { KINDS } from '#lib/modules/documents/kinds.ts';
	import type { BackupInfo, BusinessProfile, DocType, IndianState, IntegrityReport, MoneyAccount, StaffUser } from '#lib/types/api.ts';
	import * as api from './api.ts';
	import { getLogo, removeLogo, uploadLogo } from '#lib/services/extras.ts';
	let logo = $state<string | null>(null);

	type Tab = 'business' | 'invoice' | 'users' | 'security' | 'backup';
	const allTabs: { key: Tab; label: string; perm?: string }[] = [
		{ key: 'business', label: 'Business', perm: 'business.view' },
		{ key: 'invoice', label: 'Invoice & printing', perm: 'business.view' },
		{ key: 'users', label: 'Users & roles', perm: 'users.manage' },
		{ key: 'security', label: 'My security' },
		{ key: 'backup', label: 'Backup & data', perm: 'backup.create' }
	];
	const tabs = $derived(allTabs.filter((t) => !t.perm || app.can(t.perm)));
	let tab = $state<Tab>('business');
	let msg = $state<{ tone: 'success' | 'danger'; text: string } | null>(null);
	const ok = (text: string) => (msg = { tone: 'success', text });
	const fail = (e: unknown) => (msg = { tone: 'danger', text: errorMessage(e) });

	// Business
	let states = $state<IndianState[]>([]);
	let p = $state<BusinessProfile | null>(null);
	const canEdit = $derived(app.can('business.edit'));
	async function saveBusiness(e: SubmitEvent) {
		e.preventDefault();
		if (!p) return;
		try {
			const b = (s: string | null) => (s && s.trim() ? s.trim() : null);
			p = await api.updateBusiness({
				name: p.name, legalName: b(p.legalName), gstRegistration: p.gstRegistration,
				gstin: p.gstRegistration === 'unregistered' ? null : b(p.gstin), stateCode: p.stateCode,
				addressLine1: b(p.addressLine1), addressLine2: b(p.addressLine2), city: b(p.city), pincode: b(p.pincode),
				phone: b(p.phone), email: b(p.email), fyStartMonth: p.fyStartMonth, booksStartDate: p.booksStartDate
			});
			await app.refresh();
			ok('Business details saved');
		} catch (err) {
			fail(err);
		}
	}

	// Invoice settings
	let s = $state<Record<string, string>>({});
	let banks = $state<MoneyAccount[]>([]);
	const prefixTypes: DocType[] = ['sale_invoice', 'estimate', 'sale_order', 'delivery_challan', 'sale_return', 'purchase_order', 'purchase_return'];
	const defaultPrefix: Record<string, string> = { sale_invoice: '', estimate: 'EST-', sale_order: 'SO-', delivery_challan: 'DC-', sale_return: 'CN-', purchase_order: 'PO-', purchase_return: 'DN-' };
	async function saveInvoice() {
		try {
			for (const k of ['invoice_terms', 'invoice_footer', 'signature_name', 'print_bank_account', 'paper_size', 'invoice_theme']) await api.setSetting(k, s[k] ?? '');
			for (const t of prefixTypes) {
				const v = s[`prefix:${t}`];
				if (v !== undefined) await api.setSetting(`prefix:${t}`, v);
			}
			ok('Invoice settings saved');
		} catch (err) {
			fail(err);
		}
	}

	// Users
	let users = $state<StaffUser[]>([]);
	let addOpen = $state(false);
	let nu = $state({ username: '', displayName: '', password: '', roleKey: 'salesperson' });
	let resetFor = $state<StaffUser | null>(null);
	let resetPw = $state('');
	const roleOptions = [
		{ value: 'admin', label: 'Administrator' },
		{ value: 'accountant', label: 'Accountant' },
		{ value: 'manager', label: 'Manager' },
		{ value: 'salesperson', label: 'Salesperson' }
	];
	async function loadUsers() {
		users = await api.listUsers().catch(() => []);
	}

	// Security
	let cur = $state('');
	let np = $state('');
	let np2 = $state('');
	let pin = $state('');

	// Backup
	let bkPass = $state('');
	let bkPass2 = $state('');
	let made = $state<BackupInfo | null>(null);
	let restoreName = $state<string | null>(null);
	let restorePass = $state('');
	let restoreInfo = $state<BackupInfo | null>(null);
	let confirmRestore = $state(false);
	let integrity = $state<IntegrityReport | null>(null);
	let busy = $state(false);

	onMount(async () => {
		states = await getStates().catch(() => []);
		p = await api.getProfile().catch(() => null);
		s = await api.getSettings().catch(() => ({}));
		logo = await getLogo().catch(() => null);
		banks = (await listMoneyAccounts().catch(() => [])).filter((a) => a.kind === 'bank');
		if (app.can('users.manage')) await loadUsers();
	});

	const months = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
</script>

<PageHeader title="Settings" />

<nav class="tabs">
	{#each tabs as t (t.key)}
		<button class:on={tab === t.key} onclick={() => { tab = t.key; msg = null; }}>{t.label}</button>
	{/each}
</nav>

{#if msg}<Alert tone={msg.tone}>{msg.text}</Alert>{/if}

<section class="card">
	{#if tab === 'business' && p}
		<form class="grid" onsubmit={saveBusiness} novalidate>
			<TextField label="Business name" bind:value={p.name} required maxlength={120} disabled={!canEdit} />
			<TextField label="Legal name (if different)" value={p.legalName ?? ''} oninput={(e) => p && (p.legalName = e.currentTarget.value)} disabled={!canEdit} />
			<SelectField label="GST registration" bind:value={p.gstRegistration} disabled={!canEdit} options={[{ value: 'regular', label: 'Regular' }, { value: 'composition', label: 'Composition' }, { value: 'unregistered', label: 'Not registered' }]} />
			{#if p.gstRegistration !== 'unregistered'}
				<TextField label="GSTIN" value={p.gstin ?? ''} oninput={(e) => p && (p.gstin = e.currentTarget.value)} maxlength={15} disabled={!canEdit} />
			{/if}
			<SelectField label="State" bind:value={p.stateCode} disabled={!canEdit} options={states.map((x) => ({ value: x.code, label: `${x.name} (${x.code})` }))} />
			<TextField label="Phone" value={p.phone ?? ''} oninput={(e) => p && (p.phone = e.currentTarget.value)} disabled={!canEdit} />
			<TextField label="Email" value={p.email ?? ''} oninput={(e) => p && (p.email = e.currentTarget.value)} disabled={!canEdit} />
			<TextField label="Address line 1" value={p.addressLine1 ?? ''} oninput={(e) => p && (p.addressLine1 = e.currentTarget.value)} disabled={!canEdit} />
			<TextField label="Address line 2" value={p.addressLine2 ?? ''} oninput={(e) => p && (p.addressLine2 = e.currentTarget.value)} disabled={!canEdit} />
			<TextField label="City" value={p.city ?? ''} oninput={(e) => p && (p.city = e.currentTarget.value)} disabled={!canEdit} />
			<TextField label="PIN code" value={p.pincode ?? ''} oninput={(e) => p && (p.pincode = e.currentTarget.value)} maxlength={6} disabled={!canEdit} />
			<p class="fixed">Financial year starts in {months[p.fyStartMonth - 1]} · books from {formatIsoDate(p.booksStartDate)} (fixed, so records never move between years)</p>
			{#if canEdit}<div class="actions"><Button type="submit">Save business details</Button></div>{/if}
		</form>
	{:else if tab === 'invoice'}
		<div class="stack">
			<h3>Numbering prefixes</h3>
			<p class="muted">Applies to new numbers. Numbers already issued never change.</p>
			<div class="grid">
				{#each prefixTypes as t (t)}
					<TextField label={KINDS[t].label} value={s[`prefix:${t}`] ?? defaultPrefix[t] ?? ''} oninput={(e) => (s[`prefix:${t}`] = e.currentTarget.value)} maxlength={8} disabled={!canEdit} />
				{/each}
			</div>
			<h3>Logo & layout</h3>
			<div class="logo-row">
				<div class="logo-box">{#if logo}<img src={logo} alt="Business logo" />{:else}<span class="muted">No logo</span>{/if}</div>
				{#if canEdit}
					<div class="btns">
						<Button variant="secondary" onclick={async () => { try { const l = await uploadLogo(); if (l) { logo = l; ok('Logo saved'); } } catch (err) { fail(err); } }}>Upload logo…</Button>
						{#if logo}<Button variant="ghost" onclick={async () => { try { await removeLogo(); logo = null; } catch (err) { fail(err); } }}>Remove</Button>{/if}
					</div>
					<p class="muted">PNG or JPEG, up to 512 KB. Printed on invoices and receipts.</p>
				{/if}
			</div>
			<div class="grid">
				<SelectField label="Paper size" value={s.paper_size ?? 'A4'} onchange={(e) => (s.paper_size = e.currentTarget.value)} disabled={!canEdit}
					options={[{ value: 'A4', label: 'A4 (regular printer)' }, { value: 'A5', label: 'A5 (half page)' }, { value: 'thermal80', label: 'Thermal 3 inch (80 mm)' }, { value: 'thermal58', label: 'Thermal 2 inch (58 mm)' }]} />
				<SelectField label="Invoice colour" value={s.invoice_theme ?? 'green'} onchange={(e) => (s.invoice_theme = e.currentTarget.value)} disabled={!canEdit}
					options={[{ value: 'green', label: 'Stella green' }, { value: 'blue', label: 'Corporate blue' }, { value: 'maroon', label: 'Maroon' }, { value: 'charcoal', label: 'Charcoal' }]} />
			</div>
			<h3>Printing</h3>
			<label class="ta">Terms & conditions
				<textarea rows="4" maxlength="1000" bind:value={s.invoice_terms} disabled={!canEdit}></textarea>
			</label>
			<div class="grid">
				<TextField label="Footer note" value={s.invoice_footer ?? ''} oninput={(e) => (s.invoice_footer = e.currentTarget.value)} maxlength={300} disabled={!canEdit} />
				<TextField label="Signatory name" value={s.signature_name ?? ''} oninput={(e) => (s.signature_name = e.currentTarget.value)} maxlength={80} disabled={!canEdit} />
				<SelectField label="Bank details & UPI QR on invoices" value={s.print_bank_account ?? ''} onchange={(e) => (s.print_bank_account = e.currentTarget.value)} disabled={!canEdit} options={[{ value: '', label: 'Do not print' }, ...banks.map((b) => ({ value: b.accountId, label: b.name }))]} />
			</div>
			{#if canEdit}<div class="actions"><Button onclick={saveInvoice}>Save invoice settings</Button></div>{/if}
		</div>
	{:else if tab === 'users'}
		<div class="stack">
			<div class="row-between">
				<p class="muted">Each person signs in with their own account. Their role controls what they can see and do.</p>
				<Button onclick={() => { nu = { username: '', displayName: '', password: '', roleKey: 'salesperson' }; addOpen = true; }}>+ Add user</Button>
			</div>
			<table>
				<thead><tr><th>Name</th><th>Username</th><th>Role</th><th>Status</th><th>Last sign-in</th><th></th></tr></thead>
				<tbody>
					{#each users as u (u.id)}
						<tr>
							<td>{u.displayName}</td>
							<td>{u.username}</td>
							<td>
								{#if u.isOwner}<Badge tone="brand">Owner</Badge>
								{:else}
									<select value={u.roleKey} onchange={async (e) => { try { await api.setUserRole(u.id, e.currentTarget.value); await loadUsers(); ok('Role updated'); } catch (err) { fail(err); } }}>
										{#each roleOptions as r (r.value)}<option value={r.value}>{r.label}</option>{/each}
									</select>
								{/if}
							</td>
							<td>{#if u.status === 'active'}<Badge tone="success">Active</Badge>{:else}<Badge tone="danger">Disabled</Badge>{/if}</td>
							<td class="muted">{u.lastLoginAt ? u.lastLoginAt.slice(0, 16).replace('T', ' ') : 'Never'}</td>
							<td class="r">
								{#if !u.isOwner}
									<button class="lnk" onclick={() => { resetFor = u; resetPw = ''; }}>Reset password</button>
									<button class="lnk" onclick={async () => { try { await api.setUserActive(u.id, u.status !== 'active'); await loadUsers(); } catch (err) { fail(err); } }}>{u.status === 'active' ? 'Disable' : 'Enable'}</button>
								{/if}
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
			<details>
				<summary>What each role can do</summary>
				<ul class="roles">
					<li><strong>Administrator</strong> — everything except restoring backups.</li>
					<li><strong>Accountant</strong> — all books, reports and GST; cannot manage users or business details.</li>
					<li><strong>Manager</strong> — sales, purchases, stock, payments and reports; no journal entries or audit log.</li>
					<li><strong>Salesperson</strong> — create invoices, receive payments, add customers; cannot see purchase prices, profit or edit issued invoices.</li>
				</ul>
			</details>
		</div>
	{:else if tab === 'security'}
		<div class="two">
			<form class="stack" onsubmit={async (e) => { e.preventDefault(); if (np !== np2) { fail(new Error()); msg = { tone: 'danger', text: 'New passwords do not match' }; return; } try { await api.changeMyPassword(cur, np); cur = np = np2 = ''; ok('Password changed'); } catch (err) { fail(err); } }}>
				<h3>Change password</h3>
				<TextField label="Current password" type="password" bind:value={cur} autocomplete="current-password" />
				<TextField label="New password" type="password" bind:value={np} autocomplete="new-password" hint="At least 8 characters" />
				<TextField label="Confirm new password" type="password" bind:value={np2} autocomplete="new-password" />
				<div><Button type="submit" disabled={!cur || !np}>Change password</Button></div>
			</form>
			<form class="stack" onsubmit={async (e) => { e.preventDefault(); try { await api.setMyPin(pin || null); pin = ''; await app.refresh(); ok(pin ? 'PIN saved' : 'PIN updated'); } catch (err) { fail(err); } }}>
				<h3>Quick unlock PIN</h3>
				<p class="muted">Use a 4–6 digit PIN to unlock Stella after it locks. {app.session?.user.hasPin ? 'A PIN is set.' : 'No PIN set.'}</p>
				<TextField label="New PIN" type="password" inputmode="numeric" bind:value={pin} maxlength={6} />
				<div class="btns">
					<Button type="submit" disabled={pin.length < 4}>Save PIN</Button>
					{#if app.session?.user.hasPin}<Button variant="secondary" onclick={async () => { try { await api.setMyPin(null); await app.refresh(); ok('PIN removed'); } catch (err) { fail(err); } }}>Remove PIN</Button>{/if}
				</div>
			</form>
		</div>
	{:else if tab === 'backup'}
		<div class="two">
			<div class="stack">
				<h3>Create a backup</h3>
				<p class="muted">An encrypted copy of all your businesses. Save it to a pen drive or cloud folder. You need this password to restore it — Stella cannot recover it.</p>
				<TextField label="Backup password" type="password" bind:value={bkPass} autocomplete="new-password" hint="At least 8 characters" />
				<TextField label="Confirm password" type="password" bind:value={bkPass2} autocomplete="new-password" error={bkPass2 && bkPass !== bkPass2 ? 'Passwords do not match' : undefined} />
				<div><Button loading={busy} disabled={bkPass.length < 8 || bkPass !== bkPass2} onclick={async () => { busy = true; try { made = await api.createBackup(bkPass); if (made) { ok(`Backup saved (${(made.sizeBytes / 1024).toFixed(0)} KB, ${made.documents} documents)`); bkPass = bkPass2 = ''; } } catch (err) { fail(err); } finally { busy = false; } }}>Save backup…</Button></div>
			</div>
			{#if app.can('backup.restore')}
				<div class="stack">
					<h3>Restore from backup</h3>
					<p class="muted">Replaces all current data with the backup. Your current data is kept aside on this computer first.</p>
					<div><Button variant="secondary" onclick={async () => { try { restoreName = await api.chooseBackupFile(); restoreInfo = null; } catch (err) { fail(err); } }}>Choose backup file…</Button></div>
					{#if restoreName}
						<p>File: <strong>{restoreName}</strong></p>
						<TextField label="Backup password" type="password" bind:value={restorePass} />
						<div><Button variant="secondary" disabled={!restorePass} onclick={async () => { try { restoreInfo = await api.inspectBackup(restorePass); } catch (err) { fail(err); } }}>Check backup</Button></div>
					{/if}
					{#if restoreInfo}
						<Alert tone="warning" title="This backup contains">
							{restoreInfo.businesses.join(', ')} · {restoreInfo.parties} parties · {restoreInfo.items} items · {restoreInfo.documents} documents · made {restoreInfo.createdAt.slice(0, 16).replace('T', ' ')}
						</Alert>
						<div><Button variant="danger" onclick={() => (confirmRestore = true)}>Restore this backup</Button></div>
					{/if}
				</div>
			{/if}
		</div>
		<hr />
		<div class="two">
			<div class="stack">
				<h3>Verify data</h3>
				<p class="muted">Checks the database, links between records, accounting balance and audit trail.</p>
				<div><Button variant="secondary" onclick={async () => { try { integrity = await verifyData(); } catch (err) { fail(err); } }}>Run check</Button></div>
				{#if integrity}<Alert tone={integrity.healthy ? 'success' : 'danger'}>{integrity.healthy ? 'All checks passed.' : 'Problems found — create a backup and contact support.'}</Alert>{/if}
			</div>
			{#if app.session?.user.isOwner}
				<div class="stack">
					<h3>Sample data</h3>
					<p class="muted">Adds sample customers, suppliers, items and about four months of transactions to explore Stella. Can be added once per business.</p>
					<div><Button variant="secondary" onclick={async () => { try { const r = await api.addSampleData(); ok(`Added ${r.sales} sales, ${r.purchases} purchases, ${r.expenses} expenses`); } catch (err) { fail(err); } }}>Add sample data</Button></div>
				</div>
			{/if}
		</div>
	{/if}
</section>

<Modal open={addOpen} title="Add user" width={480} onclose={() => (addOpen = false)}>
	<form id="user-form" class="stack" onsubmit={async (e) => { e.preventDefault(); try { await api.addUser(nu); addOpen = false; await loadUsers(); ok('User added'); } catch (err) { fail(err); } }}>
		<TextField label="Name" bind:value={nu.displayName} required />
		<TextField label="Username" bind:value={nu.username} required autocapitalize="none" />
		<TextField label="Password" type="password" bind:value={nu.password} required hint="They can change it after signing in" />
		<SelectField label="Role" bind:value={nu.roleKey} options={roleOptions} />
	</form>
	{#snippet footer()}
		<Button variant="secondary" onclick={() => (addOpen = false)}>Cancel</Button>
		<Button type="submit" form="user-form">Add user</Button>
	{/snippet}
</Modal>

<Modal open={resetFor !== null} title="Reset password for {resetFor?.displayName}" width={420} onclose={() => (resetFor = null)}>
	<TextField label="New password" type="password" bind:value={resetPw} />
	{#snippet footer()}
		<Button variant="secondary" onclick={() => (resetFor = null)}>Cancel</Button>
		<Button disabled={resetPw.length < 8} onclick={async () => { if (!resetFor) return; try { await api.resetUserPassword(resetFor.id, resetPw); resetFor = null; ok('Password reset'); } catch (err) { fail(err); } }}>Reset</Button>
	{/snippet}
</Modal>

<Modal open={confirmRestore} title="Replace all data with this backup?" width={460} onclose={() => (confirmRestore = false)}>
	<p>Everything currently in Stella will be replaced by the backup. A copy of your current data is kept on this computer. You will need to sign in again.</p>
	{#snippet footer()}
		<Button variant="secondary" onclick={() => (confirmRestore = false)}>Cancel</Button>
		<Button variant="danger" loading={busy} onclick={async () => { busy = true; try { await api.restoreBackup(restorePass); confirmRestore = false; await app.refresh(); } catch (err) { confirmRestore = false; fail(err); } finally { busy = false; } }}>Replace data</Button>
	{/snippet}
</Modal>

<style>
	.tabs {
		display: flex;
		gap: var(--space-1);
		margin-bottom: var(--space-4);
		border-bottom: 1px solid var(--color-border);
	}
	.tabs button {
		border: 0;
		background: none;
		padding: var(--space-2) var(--space-3);
		cursor: pointer;
		color: var(--color-text-muted);
		font-weight: var(--weight-medium);
		border-bottom: 2px solid transparent;
		margin-bottom: -1px;
	}
	.tabs button.on {
		color: var(--green-900);
		border-bottom-color: var(--green-900);
	}
	.card {
		background: var(--color-surface);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-lg);
		padding: var(--space-5);
		margin-top: var(--space-3);
	}
	.grid {
		display: grid;
		grid-template-columns: repeat(3, 1fr);
		gap: var(--space-3);
		align-items: start;
	}
	.stack {
		display: grid;
		gap: var(--space-3);
		align-content: start;
	}
	.two {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: var(--space-8);
	}
	.actions {
		grid-column: 1 / -1;
	}
	.fixed {
		grid-column: 1 / -1;
		font-size: var(--text-sm);
		color: var(--color-text-muted);
	}
	.muted {
		color: var(--color-text-muted);
		font-size: var(--text-sm);
	}
	.ta {
		display: grid;
		gap: var(--space-1);
		font-size: var(--text-sm);
		font-weight: var(--weight-medium);
	}
	textarea {
		border: 1px solid var(--color-border-strong);
		border-radius: var(--radius-md);
		padding: var(--space-2);
		font: inherit;
		resize: vertical;
	}
	.row-between {
		display: flex;
		justify-content: space-between;
		align-items: center;
		gap: var(--space-4);
	}
	table {
		width: 100%;
		border-collapse: collapse;
		font-size: var(--text-sm);
	}
	th {
		text-align: left;
		font-weight: var(--weight-medium);
		color: var(--color-text-muted);
		padding: var(--space-2);
		border-bottom: 1px solid var(--color-border);
	}
	td {
		padding: var(--space-2);
		border-bottom: 1px solid var(--gray-100);
	}
	select {
		height: 30px;
		border: 1px solid var(--color-border-strong);
		border-radius: var(--radius-sm);
	}
	.r {
		text-align: right;
	}
	.lnk {
		border: 0;
		background: none;
		color: var(--green-800);
		cursor: pointer;
		font-size: var(--text-xs);
		margin-left: var(--space-2);
	}
	.roles {
		font-size: var(--text-sm);
		color: var(--gray-700);
	}
	.btns {
		display: flex;
		gap: var(--space-2);
	}
	.logo-row {
		display: flex;
		align-items: center;
		gap: var(--space-4);
	}
	.logo-box {
		width: 140px;
		height: 72px;
		border: 1px dashed var(--color-border-strong);
		border-radius: var(--radius-md);
		display: grid;
		place-items: center;
		overflow: hidden;
	}
	.logo-box img {
		max-width: 100%;
		max-height: 100%;
		object-fit: contain;
	}
	hr {
		border: 0;
		border-top: 1px solid var(--color-border);
		margin: var(--space-6) 0;
	}
</style>
