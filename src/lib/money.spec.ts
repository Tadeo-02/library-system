import { describe, expect, it } from 'vitest';
import { formatCents, parseCents, parsePercentBp, parseSignedCents } from './money.ts';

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

describe('parseSignedCents', () => {
	it('handles signs', () => {
		expect(parseSignedCents('-1.50')).toBe(-150);
		expect(parseSignedCents('2')).toBe(200);
		expect(parseSignedCents('-x')).toBeNull();
	});
});

describe('parsePercentBp', () => {
	it.each([
		['10', 1000],
		['-2.5', -250],
		['7,5%', 750],
		['0.25', 25]
	])('%s -> %d', (input, bp) => {
		expect(parsePercentBp(input)).toBe(bp);
	});

	it.each(['', 'ten', '1.234', '--1'])('rejects %j', (input) => {
		expect(parsePercentBp(input)).toBeNull();
	});
});
