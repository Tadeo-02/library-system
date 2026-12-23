import type { Product } from './api.ts';
import { parseCents, parsePercentBp } from './money.ts';

/** What a typed discount means (sales rule 30). */
export type DiscountUnit = 'percent' | 'amount';

export interface CartLine {
	product: Product;
	qty: number;
	/** The line's discount as typed, for the whole line. Empty or missing: none. */
	discount?: string;
	/** Missing: a percentage, how every discount starts. */
	discountUnit?: DiscountUnit;
}

/**
 * A typed discount in cents (sales rule 30): a percentage of `base`, rounded down to the cent, or an amount.
 * Empty is none. Null if it isn't valid: a percentage goes from 0 to 100.
 */
export function discountCents(typed: string, unit: DiscountUnit, base: number): number | null {
	if (!typed.trim()) return 0;
	if (unit === 'amount') return parseCents(typed);
	const bp = parsePercentBp(typed);
	if (bp === null || bp < 0 || bp > 10_000) return null;
	return Math.floor((base * bp) / 10_000);
}

/** Add one unit of a product, merging with an existing line. */
export function addToCart(cart: CartLine[], product: Product): CartLine[] {
	const i = cart.findIndex((l) => l.product.id === product.id);
	if (i === -1) return [...cart, { product, qty: 1 }];
	return cart.map((l, j) => (j === i ? { ...l, qty: l.qty + 1 } : l));
}

export function setQty(cart: CartLine[], productId: number, qty: number): CartLine[] {
	if (qty <= 0) return cart.filter((l) => l.product.id !== productId);
	return cart.map((l) => (l.product.id === productId ? { ...l, qty } : l));
}

export function setDiscount(cart: CartLine[], productId: number, discount: string): CartLine[] {
	return cart.map((l) => (l.product.id === productId ? { ...l, discount } : l));
}

export function setDiscountUnit(
	cart: CartLine[],
	productId: number,
	discountUnit: DiscountUnit
): CartLine[] {
	return cart.map((l) => (l.product.id === productId ? { ...l, discountUnit } : l));
}

/** The line's discount in cents, or null if what was typed isn't valid. */
export function lineDiscount(l: CartLine): number | null {
	return discountCents(
		l.discount ?? '',
		l.discountUnit ?? 'percent',
		l.product.price_cents * l.qty
	);
}

/** The line's total, already less its own discount (sales rule 9). */
export function lineTotal(l: CartLine): number {
	return l.product.price_cents * l.qty - (lineDiscount(l) ?? 0);
}

export function subtotal(cart: CartLine[]): number {
	return cart.reduce((sum, l) => sum + lineTotal(l), 0);
}

/**
 * A sale discount typed in %, in cents, without the cents left over that no line has room for (sales rule 23): a
 * book or comic takes 10 % at most. A discount that is really over the cap comes back as it is, and the app refuses it.
 */
export function fitSaleDiscount(cart: CartLine[], discount: number): number {
	const sub = subtotal(cart);
	// A quantity like 1.5 isn't valid, and the app says so when charging.
	if (sub <= 0 || !Number.isSafeInteger(sub) || cart.some((l) => !Number.isInteger(l.qty)))
		return discount;
	let rooms = 0;
	for (const l of cart) {
		const total = lineTotal(l);
		const room =
			l.product.kind === 'other'
				? total
				: Math.floor((l.product.price_cents * l.qty) / 10) - (lineDiscount(l) ?? 0);
		// The product of two amounts can be over what a number holds exactly.
		if ((BigInt(discount) * BigInt(total)) / BigInt(sub) > BigInt(room)) return discount;
		rooms += room;
	}
	return Math.min(discount, rooms);
}

/** Lines asking for more than is in stock. */
export function shortLines(cart: CartLine[]): CartLine[] {
	return cart.filter((l) => l.qty > l.product.stock_qty);
}
