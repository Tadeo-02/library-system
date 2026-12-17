import type { Sale, SaleReturn } from './api.ts';

// Returning part of a sale (sales rules 12 and 13).

type Items = Pick<Sale, 'items'>;

/** Every unit came back: the sale shows "Devuelta", and there is nothing left to return or void. */
export function fullyReturned(s: Items): boolean {
	return s.items.length > 0 && s.items.every((i) => i.returned_qty === i.qty);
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
 */
export function dayTotals(
	sales: Pick<Sale, 'status' | 'total_cents' | 'returned_cents'>[],
	returns: Pick<SaleReturn, 'total_cents'>[]
) {
	const sold = sales.reduce(
		(sum, s) => sum + (s.status === 'voided' ? s.returned_cents : s.total_cents),
		0
	);
	const returned = returns.reduce((sum, r) => sum + r.total_cents, 0);
	return { returned, total: sold - returned };
}
