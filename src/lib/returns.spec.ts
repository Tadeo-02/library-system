import { describe, expect, it } from 'vitest';
import type { SaleItem } from './api.ts';
import { dayTotals, exchangeMethods, fullyReturned, itemsText } from './returns.ts';

const item = (title: string, qty: number, returned_qty: number): SaleItem => ({
	id: 1,
	product_id: 1,
	title,
	qty,
	returned_qty,
	unit_price_cents: 0,
	discount_cents: 0,
	line_total_cents: 0
});

describe('returns', () => {
	it('exchanges only what was paid with cash, card or transfer', () => {
		const paid = (method: 'cash' | 'other') => ({
			payment_method: 'card' as const,
			second_payment: { method, cents: 1 }
		});
		expect(exchangeMethods(paid('cash'))).toEqual(['card', 'cash']);
		expect(exchangeMethods(paid('other'))).toEqual([]);
		expect(exchangeMethods({ payment_method: 'web', second_payment: null })).toEqual([]);
	});

	it('says what came back, and when everything did', () => {
		const items = [item('Saga', 2, 1), item('Taza', 1, 0)];
		expect(itemsText({ items })).toBe('2 × Saga (devuelto: 1), 1 × Taza');
		expect(fullyReturned({ items })).toBe(false);
		expect(fullyReturned({ items: [item('Saga', 2, 2)] })).toBe(true);
	});

	it('takes a return off the day it was made', () => {
		const monday = [
			{ status: 'completed', total_cents: 3000, returned_cents: 1000, payment_method: 'cash' }
		] as const;
		expect(dayTotals([...monday], [])).toEqual({ returned: 0, total: 3000, web: 0 });
		expect(dayTotals([], [{ total_cents: 1000, payment_method: 'cash' }])).toEqual({
			returned: 1000,
			total: -1000,
			web: 0
		});
	});

	it('a sale voided after a return adds up to 0 over both days', () => {
		const monday = dayTotals(
			[{ status: 'voided', total_cents: 3000, returned_cents: 1000, payment_method: 'cash' }],
			[]
		);
		const wednesday = dayTotals([], [{ total_cents: 1000, payment_method: 'cash' }]);
		expect(monday.total + wednesday.total).toBe(0);
	});

	it('keeps web sales in the total and shows their part apart (sales rule 25)', () => {
		const day = dayTotals(
			[
				{ status: 'completed', total_cents: 3000, returned_cents: 0, payment_method: 'cash' },
				{ status: 'completed', total_cents: 2000, returned_cents: 0, payment_method: 'web' },
				{ status: 'voided', total_cents: 900, returned_cents: 0, payment_method: 'web' }
			],
			[{ total_cents: 500, payment_method: 'web' }]
		);
		expect(day).toEqual({ returned: 500, total: 4500, web: 1500 });
	});
});
