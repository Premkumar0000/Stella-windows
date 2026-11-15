import { call } from '#lib/services/ipc.ts';
import type { BankAccountInput, MoneyAccount } from '#lib/types/api.ts';

export const listMoneyAccounts = () => call<MoneyAccount[]>('list_money_accounts');
export const createBankAccount = (input: BankAccountInput) => call<MoneyAccount>('create_bank_account', { input });
