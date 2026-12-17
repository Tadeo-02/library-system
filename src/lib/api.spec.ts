import { expect, it } from 'vitest';
import {
	dayStartUtc,
	daysSince,
	isShortStockError,
	loadedLater,
	localDay,
	newRequestId,
	SHORT_STOCK
} from './api.ts';

it('counts whole days since a database time', () => {
	const now = Date.parse('2026-12-14T12:00:00Z');
	expect(daysSince('2026-12-14 11:00:00', now)).toBe(0);
	expect(daysSince('2026-12-06 11:00:00', now)).toBe(8);
});

it('makes a new UUID v4 for each sale', () => {
	const a = newRequestId();
	expect(a).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
	expect(newRequestId()).not.toBe(a);
});

it('makes a UUID v4 without randomUUID too', () => {
	const randomUUID = crypto.randomUUID;
	try {
		Object.defineProperty(crypto, 'randomUUID', { value: undefined, configurable: true });
		expect(newRequestId()).toMatch(
			/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/
		);
	} finally {
		Object.defineProperty(crypto, 'randomUUID', { value: randomUUID, configurable: true });
	}
});

it('knows the question about selling without stock', () => {
	expect(isShortStockError(SHORT_STOCK)).toBe(true);
	expect(isShortStockError('"Saga 1": solo hay 1 en stock')).toBe(false);
});

it('works out when a local day starts, in UTC', () => {
	const start = new Date(dayStartUtc('2026-12-10').replace(' ', 'T') + 'Z');
	expect([start.getFullYear(), start.getMonth(), start.getDate(), start.getHours()]).toEqual([
		2026, 11, 10, 0
	]);
	expect(localDay(dayStartUtc('2026-12-10'))).toBe('2026-12-10');
});

it('says when a sale was loaded only if it was on a later day', () => {
	const noon = (day: string) => {
		const d = new Date(dayStartUtc(day).replace(' ', 'T') + 'Z');
		d.setHours(12);
		return d.toISOString().slice(0, 19).replace('T', ' ');
	};
	expect(loadedLater({ sold_at: noon('2026-12-10'), created_at: noon('2026-12-10') })).toBeNull();
	expect(loadedLater({ sold_at: noon('2026-12-10'), created_at: noon('2026-12-12') })).toMatch(
		/12/
	);
});
