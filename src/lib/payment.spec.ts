import { describe, expect, it } from 'vitest';
import { paymentText } from './labels.ts';
import { splitPayment } from './payment.ts';

describe('splitPayment', () => {
	it('types the digital part and leaves the rest to cash, in either order', () => {
		expect(splitPayment('cash', 'card', '7.000', 1200000)).toEqual({
			typedMethod: 'card',
			restMethod: 'cash',
			rest: 500000,
			second: { method: 'card', cents: 700000 }
		});
		expect(splitPayment('card', 'cash', '7.000', 1200000)).toEqual({
			typedMethod: 'card',
			restMethod: 'cash',
			rest: 500000,
			second: { method: 'cash', cents: 500000 }
		});
	});

	it('types the second one when both are digital', () => {
		const s = splitPayment('card', 'transfer', '2000', 1200000);
		expect(s.typedMethod).toBe('transfer');
		expect(s.second).toEqual({ method: 'transfer', cents: 200000 });
	});

	it('types the other part with cash and other, in either order', () => {
		const second = splitPayment('cash', 'other', '2000', 1200000);
		expect([second.typedMethod, second.rest]).toEqual(['other', 1000000]);
		const first = splitPayment('other', 'cash', '2000', 1200000);
		expect(first.typedMethod).toBe('other');
		expect(first.second).toEqual({ method: 'cash', cents: 1000000 });
	});

	it('needs more than 0 and less than the total', () => {
		for (const typed of ['', '0', 'x', '12.000', '13.000'])
			expect(splitPayment('cash', 'card', typed, 1200000).second).toBeNull();
	});
});

describe('paymentText', () => {
	it('names one method, or both with their amounts', () => {
		const sale = { payment_method: 'cash', total_cents: 1200000, second_payment: null } as const;
		expect(paymentText(sale)).toBe('Efectivo');
		const both = paymentText({ ...sale, second_payment: { method: 'card', cents: 700000 } });
		expect(both.replace(/\s/g, ' ')).toBe('Efectivo $ 5.000 + Tarjeta $ 7.000');
	});
});
