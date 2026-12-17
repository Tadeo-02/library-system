import { expect, it } from 'vitest';
import { isShortStockError, newRequestId, SHORT_STOCK } from './api.ts';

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
