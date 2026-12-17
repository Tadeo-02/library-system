import { expect, it } from 'vitest';
import { daysSince, isShortStockError, newRequestId, SHORT_STOCK } from './api.ts';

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
