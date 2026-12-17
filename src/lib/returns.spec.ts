import { describe, expect, it } from 'vitest';
import type { SaleItem } from './api.ts';
import { dayTotals, fullyReturned, itemsText } from './returns.ts';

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
	it('says what came back, and when everything did', () => {
		const items = [item('Saga', 2, 1), item('Taza', 1, 0)];
		expect(itemsText({ items })).toBe('2 × Saga (devuelto: 1), 1 × Taza');
		expect(fullyReturned({ items })).toBe(false);
		expect(fullyReturned({ items: [item('Saga', 2, 2)] })).toBe(true);
	});

	it('takes a return off the day it was made', () => {
		const monday = [{ status: 'completed', total_cents: 3000, returned_cents: 1000 }] as const;
		expect(dayTotals([...monday], [])).toEqual({ returned: 0, total: 3000 });
		expect(dayTotals([], [{ total_cents: 1000 }])).toEqual({ returned: 1000, total: -1000 });
	});

	it('a sale voided after a return adds up to 0 over both days', () => {
		const monday = dayTotals([{ status: 'voided', total_cents: 3000, returned_cents: 1000 }], []);
		const wednesday = dayTotals([], [{ total_cents: 1000 }]);
		expect(monday.total + wednesday.total).toBe(0);
	});
});
