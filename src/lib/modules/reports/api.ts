import { call } from '#lib/services/ipc.ts';
import type { Gstr1, Report, ReportRequest } from '#lib/types/api.ts';

export const runReport = (request: ReportRequest) => call<Report>('run_report', { request });
export const exportReport = (request: ReportRequest) => call<string | null>('export_report', { request });
export const gstr1Report = (from: string, to: string) => call<Gstr1>('gstr1_report', { from, to });
export const exportGstr1 = (from: string, to: string) => call<string | null>('export_gstr1', { from, to });
