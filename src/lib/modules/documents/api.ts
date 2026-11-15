import { call } from '#lib/services/ipc.ts';
import type { DocRow, DocType, Document, DocumentInput, PaymentInput, PaymentRow, Preview } from '#lib/types/api.ts';

export const previewDocument = (docType: DocType, input: DocumentInput) => call<Preview>('preview_document', { docType, input });
export const createDocument = (docType: DocType, input: DocumentInput) => call<Document>('create_document', { docType, input });
export const listDocuments = (docType: DocType, search = '', from: string | null = null, to: string | null = null, offset = 0, limit = 50) =>
	call<DocRow[]>('list_documents', { docType, search, from, to, offset, limit });
export const getDocument = (id: string) => call<Document>('get_document', { id });
export const cancelDocument = (id: string, reason: string) => call<Document>('cancel_document', { id, reason });
export const documentUpiQr = (id: string) => call<string | null>('document_upi_qr', { id });
export const recordPayment = (direction: 'in' | 'out', input: PaymentInput) => call<PaymentRow>('record_payment', { direction, input });
export const listPayments = (direction: 'in' | 'out', offset = 0, limit = 50) => call<PaymentRow[]>('list_payments', { direction, offset, limit });
