import { call } from '#lib/services/ipc.ts';
import type { AccountRow, Cheque, JournalLineInput, JournalRow, Loan } from '#lib/types/api.ts';

export const listAccounts = () => call<AccountRow[]>('list_accounts');
export const transferMoney = (from: string, to: string, amount: number, date: string, note: string | null) =>
	call<string>('transfer_money', { from, to, amount, date, note });
export const postJournal = (date: string, narration: string, lines: JournalLineInput[]) => call<string>('post_journal', { date, narration, lines });
export const listJournals = () => call<JournalRow[]>('list_journals');
export const listCheques = () => call<Cheque[]>('list_cheques');
export const setChequeStatus = (paymentId: string, status: 'cleared' | 'bounced', note: string | null) =>
	call<void>('set_cheque_status', { paymentId, status, note });
export const listLoans = () => call<Loan[]>('list_loans');
export const createLoan = (input: { name: string; lender: string; amount: number; intoAccountId: string; interestRate: number; startDate: string }) =>
	call<Loan>('create_loan', { input });
export const payLoan = (loanId: string, principal: number, interest: number, fromAccount: string, date: string) =>
	call<Loan>('pay_loan', { loanId, principal, interest, fromAccount, date });
