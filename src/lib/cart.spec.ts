import { describe, expect, it } from 'vitest';
import {
	addToCart,
	discountCents,
	fitSaleDiscount,
	lineDiscount,
	lineTotal,
	setDiscount,
	setDiscountUnit,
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
		c = setDiscountUnit(setDiscount(c, 1, '1.500,50'), 1, 'amount');
		// One more unit keeps the discount: it is for the whole line.
		c = addToCart(c, p(1, 100000));
		expect(lineTotal(c[0])).toBe(49950);
		expect(subtotal(c)).toBe(99950);
		expect(lineDiscount(c[1])).toBe(0);
		expect(lineDiscount(setDiscount(c, 1, 'x')[0])).toBeNull();
	});

	it('takes a percentage of the whole line unless pesos are picked', () => {
		let c = setDiscount(addToCart([], p(1, 1_000_000)), 1, '20');
		expect(lineDiscount(c[0])).toBe(200_000);
		// It follows the quantity.
		c = setQty(c, 1, 2);
		expect(lineDiscount(c[0])).toBe(400_000);
		expect(lineTotal(c[0])).toBe(1_600_000);
		expect(lineDiscount(setDiscountUnit(c, 1, 'amount')[0])).toBe(2000);
	});

	it('rounds a percentage down to the cent and refuses more than 100', () => {
		expect(discountCents('10', 'percent', 1999)).toBe(199);
		expect(discountCents('7,5 %', 'percent', 1_000_000)).toBe(75_000);
		expect(discountCents('100', 'percent', 1999)).toBe(1999);
		expect(discountCents(' ', 'percent', 1999)).toBe(0);
		for (const typed of ['101', '1500', '-5', 'x'])
			expect(discountCents(typed, 'percent', 1999), typed).toBeNull();
		expect(discountCents('1.500', 'amount', 0)).toBe(150_000);
	});

	it('drops the cents of a sale discount that no line has room for', () => {
		const book = (id: number) => ({ ...p(id, 1999), kind: 'book' as const });
		const two = addToCart(addToCart([], book(1)), book(2));
		// 10 % of 3998 is 399, and each book takes 199.
		expect(fitSaleDiscount(two, 399)).toBe(398);
		expect(fitSaleDiscount(two, 300)).toBe(300);
		// Really over 10 %: left as it is, for the app to refuse.
		expect(fitSaleDiscount(two, 439)).toBe(439);
		// Merch has room for the cent.
		const mixed = addToCart(addToCart([], book(1)), { ...p(3, 1005), kind: 'other' as const });
		expect(fitSaleDiscount(mixed, 300)).toBe(300);
		expect(fitSaleDiscount([], 0)).toBe(0);
		expect(fitSaleDiscount(setQty(two, 1, 1.5), 0)).toBe(0);
	});

	it('finds lines short on stock', () => {
		const c = setQty(addToCart([], p(1, 499, 2)), 1, 3);
		expect(shortLines(c)).toHaveLength(1);
	});
});
