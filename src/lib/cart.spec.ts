import { describe, expect, it } from 'vitest';
import {
	addToCart,
	lineDiscount,
	lineTotal,
	setDiscount,
	setQty,
	shortLines,
	subtotal
} from './cart.ts';
import { testProduct } from './testing.ts';

const p = (id: number, price: number, stock = 10) =>
	testProduct({ id, title: `P${id}`, price_cents: price, stock_qty: stock });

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

	it('takes a line discount off its line and the subtotal', () => {
		let c = addToCart(addToCart([], p(1, 100000)), p(2, 50000));
		c = setDiscount(c, 1, '1.500,50');
		// One more unit keeps the discount: it is for the whole line.
		c = addToCart(c, p(1, 100000));
		expect(lineTotal(c[0])).toBe(49950);
		expect(subtotal(c)).toBe(99950);
		expect(lineDiscount(c[1])).toBe(0);
		expect(lineDiscount(setDiscount(c, 1, 'x')[0])).toBeNull();
	});

	it('finds lines short on stock', () => {
		const c = setQty(addToCart([], p(1, 499, 2)), 1, 3);
		expect(shortLines(c)).toHaveLength(1);
	});
});
