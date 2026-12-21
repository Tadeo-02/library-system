import { parseCents } from './money.ts';

/**
 * A purchase's total cost (stock rule 13): the clerk types the cost per unit or the total, whichever they
 * have. The app stores the total, which is always exact. Null when the cost isn't a valid amount.
 */
export function purchaseTotal(input: string, mode: 'unit' | 'total', qty: number): number | null {
	const cents = parseCents(input);
	if (cents === null || !Number.isInteger(qty) || qty <= 0) return null;
	return mode === 'total' ? cents : cents * qty;
}

/** The cost per unit, worked out from the total: rounded to the cent when it doesn't divide exactly. */
export function unitCost(totalCents: number, qty: number): number {
	return Math.round(totalCents / qty);
}

/**
 * Markup on cost (prices rule 13): (price − cost) ÷ cost, as a whole percentage. Null without a cost (0).
 * Negative when the price is below the cost.
 */
export function markupPercent(priceCents: number, costCents: number): number | null {
	if (costCents <= 0) return null;
	return Math.round(((priceCents - costCents) * 100) / costCents);
}
