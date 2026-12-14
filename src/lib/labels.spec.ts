import { expect, it } from 'vitest';
import { count, reasonLabel } from './labels.ts';

it('counts in Spanish', () => {
	expect(count(1, 'producto', 'productos')).toBe('1 producto');
	expect(count(0, 'producto', 'productos')).toBe('0 productos');
	expect(count(12001, 'producto', 'productos')).toBe('12.001 productos');
});

it('shows a reason it does not know as it is', () => {
	expect(reasonLabel('loss')).toBe('Pérdida');
	expect(reasonLabel('new')).toBe('new');
});
