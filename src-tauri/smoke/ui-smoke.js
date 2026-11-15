// Development-only UI smoke test, injected by the app when STELLA_UI_SMOKE=1 (debug builds only).
// Visits every page with client-side navigation, opens safe dialogs, clicks every report and tab,
// and reports script errors and on-screen error alerts back to the terminal.
(async () => {
	const invoke = window.__TAURI_INTERNALS__.invoke;
	const report = (page, data) => invoke('dev_report', { page, data: JSON.stringify(data) }).catch(() => {});
	const errors = [];
	window.addEventListener('error', (e) => errors.push(String(e.message || e)));
	window.addEventListener('unhandledrejection', (e) => errors.push('promise: ' + String(e.reason && (e.reason.message || e.reason))));
	const wait = (ms) => new Promise((r) => setTimeout(r, ms));
	const go = async (href) => {
		const a = document.createElement('a');
		a.href = href;
		document.body.appendChild(a);
		a.click();
		a.remove();
		await wait(1600);
	};
	const alerts = () => [...document.querySelectorAll('.alert.danger, [role=alert]')].map((e) => e.innerText.trim()).filter(Boolean);
	const check = async (page) => {
		const main = document.querySelector('main.content');
		await report(page, { errors: errors.splice(0), alerts: alerts(), text: main ? main.innerText.length : 0, buttons: main ? main.querySelectorAll('button').length : 0 });
	};
	const clickByText = async (text) => {
		const b = [...document.querySelectorAll('main.content button')].find((x) => x.innerText.trim().startsWith(text) && !x.disabled);
		if (!b) return false;
		b.click();
		await wait(900);
		return true;
	};
	const closeDialog = async () => {
		document.querySelectorAll('dialog[open]').forEach((d) => d.close());
		await wait(400);
	};

	const pages = [
		'/', '/parties', '/items', '/sales', '/sales?tab=estimate', '/sales?tab=sale_order', '/sales?tab=delivery_challan',
		'/sales?tab=sale_return', '/sales?tab=payments', '/purchases', '/purchases?tab=purchase_order', '/purchases?tab=purchase_return',
		'/purchases?tab=payments', '/expenses', '/cash-bank', '/gst', '/settings', '/businesses/new',
		'/documents/new?type=sale_invoice', '/documents/new?type=estimate', '/documents/new?type=sale_order',
		'/documents/new?type=delivery_challan', '/documents/new?type=sale_return', '/documents/new?type=purchase_bill',
		'/documents/new?type=purchase_order', '/documents/new?type=purchase_return'
	];
	for (const p of pages) {
		await go(p);
		await check(p);
	}

	// Open each document type's first record.
	for (const tab of ['sale_invoice', 'estimate', 'sale_order', 'delivery_challan', 'sale_return']) {
		await go('/sales?tab=' + tab);
		const link = document.querySelector('main.content table a[href^="/documents/"]');
		if (link) { await go(link.getAttribute('href')); await check('view ' + tab); }
	}
	for (const tab of ['purchase_bill', 'purchase_order', 'purchase_return']) {
		await go('/purchases?tab=' + tab);
		const link = document.querySelector('main.content table a[href^="/documents/"]');
		if (link) { await go(link.getAttribute('href')); await check('view ' + tab); }
	}

	// Safe dialogs: open, check, close.
	const dialogs = [
		['/parties', 'Add party'], ['/items', 'Add item'], ['/items', 'Godowns'], ['/expenses', 'Add expense'],
		['/cash-bank', 'Transfer money'], ['/cash-bank', 'Add bank account']
	];
	for (const [p, label] of dialogs) {
		await go(p);
		const ok = await clickByText(label);
		await report(`dialog ${label}`, { opened: ok && !!document.querySelector('dialog[open]'), errors: errors.splice(0), alerts: alerts() });
		await closeDialog();
	}
	// First party and first item detail panes.
	await go('/parties');
	document.querySelector('main.content li button')?.click();
	await wait(900);
	await check('party detail');
	await go('/items');
	document.querySelector('main.content tbody tr')?.click();
	await wait(900);
	await check('item detail');

	// Every Cash & Bank tab, Settings tab and report.
	await go('/cash-bank');
	for (const t of ['Transfers', 'Cheques', 'Loans', 'Accounts']) { await clickByText(t); await check('cash-bank ' + t); }
	await go('/settings');
	for (const t of ['Business', 'Invoice', 'Users', 'My security', 'Backup']) {
		const b = [...document.querySelectorAll('nav.tabs button')].find((x) => x.innerText.startsWith(t));
		if (b) { b.click(); await wait(800); }
		await check('settings ' + t);
	}
	await go('/reports');
	const groups = [...document.querySelectorAll('.picker .grp')];
	for (const g of groups) {
		g.click();
		await wait(800);
		for (const chip of [...document.querySelectorAll('.chips .chip')]) {
			chip.click();
			await wait(1100);
			const table = document.querySelector('.rt table');
			const rt = document.querySelector('.rt');
			await report('report ' + chip.innerText, {
				errors: errors.splice(0), alerts: alerts(), rows: document.querySelectorAll('.rt tbody tr').length,
				sideScroll: rt ? rt.scrollWidth > rt.clientWidth + 2 : false, tableWidth: table ? table.scrollWidth : 0, boxWidth: rt ? rt.clientWidth : 0
			});
		}
	}
	await go('/gst');
	for (const s of [...document.querySelectorAll('.sections button')]) { s.click(); await wait(500); await check('gst ' + s.innerText.split('\n')[0]); }
	await report('DONE', {});
})();
