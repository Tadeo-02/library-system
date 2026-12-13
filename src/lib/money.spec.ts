import { describe, expect, it } from 'vitest';
import { formatCents, parseCents } from './money.ts';

describe('parseCents', () => {
	it.each([
		['12', 1200],
		['12.5', 1250],
		['12,50', 1250],
		['$1,234.99', 123499],
		['1.234,99', 123499],
		['1,234', 123400],
		['0.99', 99],
		[' 7 ', 700]
	])('%s -> %d', (input, cents) => {
		expect(parseCents(input)).toBe(cents);
	});

	it.each(['', 'abc', '-5'])('rejects %j', (input) => {
		expect(parseCents(input)).toBeNull();
	});
});

describe('formatCents', () => {
	it('formats cents as currency', () => {
		expect(formatCents(123499, 'en-US')).toBe('$1,234.99');
	});
});
