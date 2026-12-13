/** Money is handled as integer cents everywhere. Never floats. */

export function formatCents(cents: number, locale?: string, currency = 'USD'): string {
	return new Intl.NumberFormat(locale, { style: 'currency', currency }).format(cents / 100);
}

/** Parse a typed price like "12", "12.5", "12,50" or "$1,234.99" into cents. */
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
