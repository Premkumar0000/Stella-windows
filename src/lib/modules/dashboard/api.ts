import { call } from '#lib/services/ipc.ts';
import type { DashboardSummary, IntegrityReport } from '#lib/types/api.ts';

export const dashboardSummary = () => call<DashboardSummary>('dashboard_summary');
export const verifyData = () => call<IntegrityReport>('verify_data');
import type { RecentTxn, TrendPoint } from '#lib/types/api.ts';

export const salesTrend = (period: 'week' | 'month' | 'year') => call<TrendPoint[]>('sales_trend', { period });
export const recentTransactions = () => call<RecentTxn[]>('recent_transactions');
