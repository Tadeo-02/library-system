/** Money is handled as integer cents everywhere. Never floats. */

const pesos = (decimals: number) =>
	new Intl.NumberFormat('es-AR', {
		style: 'currency',
		currency: 'ARS',
		minimumFractionDigits: decimals,
		maximumFractionDigits: decimals
	});
const whole = pesos(0);
const withCents = pesos(2);

/** "$ 9.090", or "$ 9.090,50" when there are cents. */
export function formatCents(cents: number): string {
	return (cents % 100 === 0 ? whole : withCents).format(cents / 100);
}

/** A price to edit in a text box: "9090" or "9090,50". */
export function centsToInput(cents: number): string {
	return cents % 100 === 0 ? String(cents / 100) : (cents / 100).toFixed(2).replace('.', ',');
}

/** Parse a typed price like "12", "12.5", "9.000", "9.000,50" or "$1,234.99" into cents. */
export function parseCents(input: string): number | null {
	let s = input.trim().replace(/[^\d.,-]/g, '');
	if (!s || s.startsWith('-')) return null;
	const lastSep = Math.max(s.lastIndexOf('.'), s.lastIndexOf(','));
	// A separator followed by 1-2 digits at the end is the decimal mark.
	if (lastSep >= 0 && s.length - lastSep - 1 <= 2) {
		const whole = s.slice(0, lastSep).replace(/[.,]/g, '');
		const frac = s.slice(lastSep + 1).padEnd(2, '0');
		s = `${whole || '0'}${frac}`;
		return /^\d+$/.test(s) ? Number(s) : null;
	}
	s = s.replace(/[.,]/g, '');
	return /^\d+$/.test(s) ? Number(s) * 100 : null;
}

/** Like parseCents but allows a leading minus, e.g. "-1.50" -> -150. */
export function parseSignedCents(input: string): number | null {
	const s = input.trim();
	if (s.startsWith('-')) {
		const c = parseCents(s.slice(1));
		return c === null ? null : -c;
	}
	return parseCents(s);
}

/** Percent text to basis points: "10" -> 1000, "-2.5" -> -250, "7,5%" -> 750. */
export function parsePercentBp(input: string): number | null {
	const s = input.trim().replace('%', '').replace(',', '.');
	if (!/^-?\d+(\.\d{1,2})?$/.test(s)) return null;
	return Math.round(Number(s) * 100);
}
