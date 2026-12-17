import { expect, it } from 'vitest';
import { purchaseTotal, unitCost } from './cost.ts';

it('works out the total from the cost per unit, or takes the total as it is', () => {
	expect(purchaseTotal('1.500', 'unit', 3)).toBe(450000);
	expect(purchaseTotal('1000', 'total', 3)).toBe(100000);
	expect(purchaseTotal('', 'unit', 3)).toBeNull();
	expect(purchaseTotal('abc', 'total', 3)).toBeNull();
	expect(purchaseTotal('100', 'unit', 0)).toBeNull();
});

it('shows the cost per unit from the total', () => {
	expect(unitCost(100000, 3)).toBe(33333);
	expect(unitCost(450000, 3)).toBe(150000);
});
