import type { Product } from './api.ts';

export interface CartLine {
	product: Product;
	qty: number;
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

export function subtotal(cart: CartLine[]): number {
	return cart.reduce((sum, l) => sum + l.product.price_cents * l.qty, 0);
}

/** Lines asking for more than is in stock. */
export function shortLines(cart: CartLine[]): CartLine[] {
	return cart.filter((l) => l.qty > l.product.stock_qty);
}
