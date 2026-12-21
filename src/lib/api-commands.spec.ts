import { beforeEach, expect, it, vi } from 'vitest';

const invoke = vi.hoisted(() =>
	vi.fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>(() =>
		Promise.resolve(undefined)
	)
);
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

import handleRs from '../../src-tauri/db/src/handle.rs?raw';
import libRs from '../../src-tauri/src/lib.rs?raw';
import { api, isSharedCodeError, localTime, today } from './api.ts';

/** The data commands `handle` knows, and the Tauri commands the app registers. */
const dataCommands = new Set([...handleRs.matchAll(/^\s*"([a-z_]+)" =>/gm)].map((m) => m[1]));
const tauriCommands = new Set(
	[
		...libRs
			.slice(libRs.indexOf('generate_handler!'))
			.split(']')[0]
			.matchAll(/commands::([a-z_]+)/g)
	].map((m) => m[1])
);

beforeEach(() => invoke.mockClear());

/** Calls every method of `api` with placeholder arguments and returns what reached `invoke`. */
async function callEverything() {
	for (const fn of Object.values(api) as ((...a: unknown[]) => Promise<unknown>)[]) {
		await fn(1, 2, 3, 4, 5, 6);
	}
	return invoke.mock.calls;
}

it('sends each data command to one that Rust handles', async () => {
	const names = (await callEverything())
		.filter(([cmd]) => cmd === 'call')
		.map(([, args]) => args?.name as string);
	expect(names.length).toBeGreaterThan(0);
	for (const name of names) expect(dataCommands, name).toContain(name);
});

it('calls only Tauri commands that the app registers', async () => {
	for (const [cmd] of await callEverything()) expect(tauriCommands, cmd).toContain(cmd);
});

it('sends data command arguments snake_case', async () => {
	await api.adjustStock(7, 2, 'purchase', 'caja', 1500, '2026-12-10 03:00:00');
	expect(invoke).toHaveBeenCalledWith('call', {
		name: 'adjust_stock',
		args: {
			product_id: 7,
			delta: 2,
			reason: 'purchase',
			note: 'caja',
			cost_cents: 1500,
			day_start: '2026-12-10 03:00:00'
		}
	});
	const sale = {
		items: [],
		payment_method: 'cash',
		second_payment: null,
		discount_cents: 0,
		request_id: 'x'
	} as const;
	await api.createSale({ ...sale, items: [] });
	expect(invoke).toHaveBeenLastCalledWith('call', {
		name: 'create_sale',
		args: { sale: { ...sale, items: [] }, allow_short: false }
	});
});

it('sends Tauri command arguments camelCase, as Tauri expects', async () => {
	await api.restoreBackup({ name: 'b.sqlite', in_extra: true } as never);
	expect(invoke).toHaveBeenCalledWith('restore_backup', { name: 'b.sqlite', inExtra: true });
	await api.pairWithServer('http://10.0.0.2:8000', 'Caja', '1234');
	expect(invoke).toHaveBeenLastCalledWith('pair_with_server', {
		serverUrl: 'http://10.0.0.2:8000',
		deviceName: 'Caja',
		code: '1234'
	});
});

it('knows a save refused only for a shared code', () => {
	expect(isSharedCodeError('Error: "Saga 1" ya usa este código')).toBe(true);
	expect(isSharedCodeError('Falta el título')).toBe(false);
});

it('gives today as a local YYYY-MM-DD', () => {
	expect(today()).toMatch(/^\d{4}-\d{2}-\d{2}$/);
});

it('shows a UTC time in local time, with the date if asked', () => {
	expect(localTime('2026-12-10 15:04:00')).toMatch(/^\d{2}:\d{2}$/);
	expect(localTime('2026-12-10 15:04:00', true)).toMatch(/\d{2}:\d{2}/);
	expect(localTime('2026-12-10 15:04:00', true).length).toBeGreaterThan(5);
});
