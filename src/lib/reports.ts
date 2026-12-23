import type { MonthSales } from './api.ts';

// Sales by month (docs/negocio/reports.md).

const names = [
	'Enero',
	'Febrero',
	'Marzo',
	'Abril',
	'Mayo',
	'Junio',
	'Julio',
	'Agosto',
	'Septiembre',
	'Octubre',
	'Noviembre',
	'Diciembre'
];

/** `month`: 1 to 12. */
export function monthName(month: number): string {
	return names[month - 1];
}

/** "YYYY-MM", to compare with the start of a local day. */
export function monthKey(year: number, month: number): string {
	return `${year}-${String(month).padStart(2, '0')}`;
}

/** Months still to come are left out, unless they have sales or money (the PC's clock is behind). */
export function monthsToShow(months: MonthSales[], year: number, today: string): MonthSales[] {
	return months.filter(
		(m) =>
			monthKey(year, m.month) <= today.slice(0, 7) ||
			m.sales > 0 ||
			m.returned_cents > 0 ||
			m.total_cents !== 0
	);
}

export function yearTotals(months: MonthSales[]): Omit<MonthSales, 'month'> {
	const sum = (key: keyof MonthSales) => months.reduce((total, m) => total + m[key], 0);
	return {
		sales: sum('sales'),
		returned_cents: sum('returned_cents'),
		web_cents: sum('web_cents'),
		total_cents: sum('total_cents')
	};
}
