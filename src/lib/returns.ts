import type { Payment, Sale, SaleReturn } from './api.ts';

// Returning part of a sale (sales rules 12 and 13).

type Items = Pick<Sale, 'items'>;

/** Every unit came back: the sale shows "Devuelta", and there is nothing left to return or void. */
export function fullyReturned(s: Items): boolean {
	return s.items.length > 0 && s.items.every((i) => i.returned_qty === i.qty);
}

/**
 * The methods what came back in an exchange can count by. None for a sale paid on the website or, even in part,
 * with the old "Otro": those aren't exchanged (sales rule 34).
 */
export function exchangeMethods(s: Pick<Sale, 'payment_method' | 'second_payment'>): Payment[] {
	const methods = saleMethods(s);
	return methods.some((m) => m === 'web' || m === 'other') ? [] : methods;
}

/** The one or two methods a sale was paid with. */
export function saleMethods(s: Pick<Sale, 'payment_method' | 'second_payment'>): Payment[] {
	return s.second_payment ? [s.payment_method, s.second_payment.method] : [s.payment_method];
}

/** "2 × Saga, 1 × Taza (devuelto: 1)". */
export function itemsText(s: Items): string {
	return s.items
		.map((i) => `${i.qty} × ${i.title}${i.returned_qty ? ` (devuelto: ${i.returned_qty})` : ''}`)
		.join(', ');
}

/**
 * The money of one day. A return takes money off the day it was made, not the day of its sale. A voided sale
 * leaves its day, but what had already been returned of it stays: that money was taken off on its own day.
 * `web` is the part of `total` paid on the website, shown apart: it is not money in the drawer (sales rule 25).
 */
export function dayTotals(
	sales: Pick<Sale, 'status' | 'total_cents' | 'returned_cents' | 'payment_method'>[],
	returns: Pick<SaleReturn, 'total_cents' | 'payment_method'>[]
) {
	const net = (s: typeof sales, r: typeof returns) =>
		s.reduce((sum, x) => sum + (x.status === 'voided' ? x.returned_cents : x.total_cents), 0) -
		r.reduce((sum, x) => sum + x.total_cents, 0);
	const returned = returns.reduce((sum, r) => sum + r.total_cents, 0);
	const isWeb = (x: { payment_method: Payment }) => x.payment_method === 'web';
	return {
		returned,
		total: net(sales, returns),
		web: net(sales.filter(isWeb), returns.filter(isWeb))
	};
}
