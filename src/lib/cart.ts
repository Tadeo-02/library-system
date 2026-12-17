import type { Product } from './api.ts';
import { parseCents } from './money.ts';

export interface CartLine {
	product: Product;
	qty: number;
	/** The line's discount as typed, for the whole line. Empty or missing: none. */
	discount?: string;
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

/** The line's discount in cents, or null if what was typed isn't an amount. */
export function lineDiscount(l: CartLine): number | null {
	return l.discount?.trim() ? parseCents(l.discount) : 0;
}

/** The line's total, already less its own discount (sales rule 9). */
export function lineTotal(l: CartLine): number {
	return l.product.price_cents * l.qty - (lineDiscount(l) ?? 0);
}

export function subtotal(cart: CartLine[]): number {
	return cart.reduce((sum, l) => sum + lineTotal(l), 0);
}

/** Lines asking for more than is in stock. */
export function shortLines(cart: CartLine[]): CartLine[] {
	return cart.filter((l) => l.qty > l.product.stock_qty);
}
