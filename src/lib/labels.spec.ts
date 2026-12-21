import { expect, it } from 'vitest';
import { count, priceChangeLabel, reasonLabel } from './labels.ts';

it('counts in Spanish', () => {
	expect(count(1, 'producto', 'productos')).toBe('1 producto');
	expect(count(0, 'producto', 'productos')).toBe('0 productos');
	expect(count(12001, 'producto', 'productos')).toBe('12.001 productos');
});

it('shows a reason it does not know as it is', () => {
	expect(reasonLabel('loss')).toBe('Pérdida');
	expect(reasonLabel('new')).toBe('new');
});

it('describes a bulk price change', () => {
	expect(priceChangeLabel('percent', 1000)).toBe('+10 %');
	expect(priceChangeLabel('percent', -550)).toBe('-5,5 %');
	expect(priceChangeLabel('import', 0)).toBe('Lista de precios');
	expect(priceChangeLabel('amount', 50000)).toMatch(/^\+\$\s500$/);
	expect(priceChangeLabel('amount', -50000)).toMatch(/^-\$\s500$/);
	expect(priceChangeLabel('set', 900000)).toMatch(/^Fijado en \$\s9\.000$/);
});
