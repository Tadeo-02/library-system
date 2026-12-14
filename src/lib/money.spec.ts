import { describe, expect, it } from 'vitest';
import {
	centsToInput,
	formatCents,
	parseCents,
	parsePercentBp,
	parseSignedCents
} from './money.ts';

describe('parseCents', () => {
	it.each([
		['12', 1200],
		['12.5', 1250],
		['12,50', 1250],
		['$1,234.99', 123499],
		['1.234,99', 123499],
		['1,234', 123400],
		['9000', 900000],
		['9.000', 900000],
		['$ 9.000', 900000],
		['9.000,50', 900050],
		['1.234.567', 123456700],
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
	// Intl puts a no-break space after the sign.
	it.each([
		[909000, '$\u00a09.090'],
		[909050, '$\u00a09.090,50'],
		[123456700, '$\u00a01.234.567'],
		[0, '$\u00a00'],
		[-9000, '-$\u00a090']
	])('%d -> %s', (cents, text) => {
		expect(formatCents(cents)).toBe(text);
	});
});

describe('centsToInput', () => {
	it.each([0, 5, 900000, 900050])('%d reads back the same', (cents) => {
		expect(parseCents(centsToInput(cents))).toBe(cents);
	});
	it('uses a decimal comma only when needed', () => {
		expect(centsToInput(900000)).toBe('9000');
		expect(centsToInput(900050)).toBe('9000,50');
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
