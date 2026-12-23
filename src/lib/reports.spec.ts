import { expect, it } from 'vitest';
import type { MonthSales } from './api.ts';
import { monthName, monthsToShow, yearTotals } from './reports.ts';

const month = (n: number, total_cents = 0): MonthSales => ({
	month: n,
	sales: total_cents ? 1 : 0,
	returned_cents: 0,
	web_cents: 0,
	total_cents
});
const year = Array.from({ length: 12 }, (_, i) => month(i + 1, i === 0 ? 5000 : 0));

it('names the months in Spanish', () => {
	expect(monthName(1)).toBe('Enero');
	expect(monthName(12)).toBe('Diciembre');
});

it('leaves out the months that have not come yet', () => {
	expect(monthsToShow(year, 2026, '2026-03-15').map((m) => m.month)).toEqual([1, 2, 3]);
	expect(monthsToShow(year, 2025, '2026-03-15')).toHaveLength(12);
});

it('never hides a month with money, even if the clock of the PC is behind', () => {
	const ahead = year.map((m) => (m.month === 5 ? month(5, 900) : m));
	expect(monthsToShow(ahead, 2026, '2026-03-15').map((m) => m.month)).toEqual([1, 2, 3, 5]);
});

it('shows a month whose only money is what a voided sale had given back in another month', () => {
	const ahead = year.map((m) => (m.month === 5 ? { ...month(5), total_cents: 1000 } : m));
	expect(monthsToShow(ahead, 2026, '2026-03-15').map((m) => m.month)).toContain(5);
});

it('adds up the year', () => {
	const months = [
		{ month: 1, sales: 2, returned_cents: 500, web_cents: 1000, total_cents: 4500 },
		{ month: 2, sales: 1, returned_cents: 700, web_cents: 0, total_cents: -200 }
	];
	expect(yearTotals(months)).toEqual({
		sales: 3,
		returned_cents: 1200,
		web_cents: 1000,
		total_cents: 4300
	});
});
