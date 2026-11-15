import { call } from '#lib/services/ipc.ts';
import type { Overdue } from '#lib/types/api.ts';

export const overdueInvoices = () => call<Overdue[]>('overdue_invoices');
export const shareDocument = (id: string, channel: 'whatsapp' | 'email', reminder = false) => call<void>('share_document', { id, channel, reminder });
export const getLogo = () => call<string | null>('get_logo');
export const uploadLogo = () => call<string | null>('upload_logo');
export const removeLogo = () => call<void>('remove_logo');
export const exportGstr1Json = (from: string, to: string) => call<string | null>('export_gstr1_json', { from, to });

async function preparePrint() {
	// Paginated tables render every row while printing; give the UI a moment to update first.
	window.dispatchEvent(new Event('stella-print-start'));
	await new Promise((r) => setTimeout(r, 200));
}

/** Opens the system print dialog. `paper`: A4 | A5 | thermal80 | thermal58. */
export async function printPage(paper = 'A4'): Promise<void> {
	await preparePrint();
	await call<void>('print_page', { paper });
}

/** Saves what is on screen straight to a PDF file the user chooses. Returns the file name or null. */
export async function savePdf(fileName: string, paper = 'A4'): Promise<string | null> {
	await preparePrint();
	return call<string | null>('save_pdf', { paper, fileName });
}
