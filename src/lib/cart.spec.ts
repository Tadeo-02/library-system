import { describe, expect, it } from 'vitest';
import type { Product } from './api.ts';
import { addToCart, setQty, shortLines, subtotal } from './cart.ts';

const p = (id: number, price: number, stock = 10): Product => ({
	id,
	kind: 'comic',
	isbn: null,
	barcode: null,
	title: `P${id}`,
	authors: null,
	series: null,
	issue_number: null,
	price_cents: price,
	stock_qty: stock
});

describe('cart', () => {
	it('merges repeated products and totals', () => {
		let c = addToCart([], p(1, 499));
		c = addToCart(c, p(1, 499));
		c = addToCart(c, p(2, 1000));
		expect(c.map((l) => l.qty)).toEqual([2, 1]);
		expect(subtotal(c)).toBe(1998);
	});

	it('sets and removes quantities', () => {
		let c = addToCart([], p(1, 499));
		c = setQty(c, 1, 5);
		expect(c[0].qty).toBe(5);
		expect(setQty(c, 1, 0)).toEqual([]);
	});

	it('finds lines short on stock', () => {
		const c = setQty(addToCart([], p(1, 499, 2)), 1, 3);
		expect(shortLines(c)).toHaveLength(1);
	});
});
