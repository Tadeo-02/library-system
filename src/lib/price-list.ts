import { parseCents } from './money.ts';

/**
 * A publisher's price list (prices rules 16 to 22). The PC reads the file into rows of text; this finds the
 * columns and turns each row into a code and a new price. The database matches them with the products.
 */

/** Where the list's data is: the header row and the columns, counted from 0. `title` may be missing. A list without
 * a header has `header` -1. */
export interface Columns {
	header: number;
	code: number;
	price: number;
	title: number | null;
}

/** One row of the list with a code. `price_cents` is null when the price can't be read (rule 21). */
export interface ListRow {
	/** The row in the file, counted from 0. */
	row: number;
	code: string;
	title: string;
	price_cents: number | null;
}

const CODE = /\b(isbn|ean|c[oó]d(igo)?|cod\.?|barras)(\b|\d)/i;
const PRICE = /\b(pvp|precio|p\.v\.p\.?)\b/i;
/** Price columns that aren't the new retail price. */
const NOT_NEW_PRICE = /anterior|viejo|\bant\b|costo|neto|s\/\s*iva|sin\s*iva|dto|desc|bonif|mayor/i;
const NEW_PRICE = /nuevo|actual|vigente|final|con\s*iva/i;
const TITLE = /t[ií]tulo|descripci[oó]n|nombre|art[ií]culo|detalle/i;

/** Rows a list can have above its headers: a logo, the publisher's name, a date. */
const HEADER_SEARCH = 30;

/**
 * Find the header row and the columns of the code and the new price (rule 17). Null when they aren't there:
 * the clerk picks them. Of several price columns it takes the one that says it is new, else the last that
 * doesn't say it is an old price or a cost: lists put the new price to the right of the old one.
 */
export function findColumns(rows: string[][]): Columns | null {
	for (let r = 0; r < Math.min(rows.length, HEADER_SEARCH); r++) {
		const cells = rows[r].map((c) => c.trim());
		const code = cells.findIndex((c) => CODE.test(c));
		const prices = cells
			.map((c, i) => ({ c, i }))
			.filter(({ c }) => PRICE.test(c) && !NOT_NEW_PRICE.test(c));
		if (code < 0 || !prices.length) continue;
		const price = (prices.find(({ c }) => NEW_PRICE.test(c)) ?? prices[prices.length - 1]).i;
		const title = cells.findIndex((c, i) => i !== code && i !== price && TITLE.test(c));
		return { header: r, code, price, title: title < 0 ? null : title };
	}
	return null;
}

/** One word with a digit ("A12", "9.78E+12"), or enough digits for an ISBN whatever else the cell says. */
const LOOKS_LIKE_CODE = /^\S*\d\S*$|(\d\D*){8}/;

/**
 * The header row of a list where `findColumns` found none and the clerk picked the columns: the row above the first
 * one that may be a product, so a logo or a title isn't read as one. When in doubt a row counts as a product: it
 * then shows in the list to load by hand, never left out without a word (rule 21). -1: every row counts.
 */
export function headerAbove(rows: string[][], code: number, price: number): number {
	const first = rows.findIndex((r) => {
		const c = (r[code] ?? '').trim();
		const p = (r[price] ?? '').trim();
		if (!c) return false;
		return LOOKS_LIKE_CODE.test(c) || (p !== '' && (/\d/.test(c) || parseCents(p) !== null));
	});
	return first < 0 ? -1 : first - 1;
}

/** The rows under the header that have a code. A price like "$ 12.500,00" or "11500.50" reads as cents. */
export function listRows(rows: string[][], cols: Columns): ListRow[] {
	const out: ListRow[] = [];
	for (let r = cols.header + 1; r < rows.length; r++) {
		const code = (rows[r][cols.code] ?? '').trim();
		if (!code) continue;
		const price = (rows[r][cols.price] ?? '').trim();
		out.push({
			row: r,
			code,
			title: cols.title === null ? '' : (rows[r][cols.title] ?? '').trim(),
			price_cents: price ? parseCents(price) : null
		});
	}
	return out;
}

/** "A", "B"… "AA": how a spreadsheet names a column, so the clerk recognizes it. */
export function columnName(i: number): string {
	let name = '';
	for (let n = i + 1; n > 0; n = Math.floor((n - 1) / 26)) {
		name = String.fromCharCode(65 + ((n - 1) % 26)) + name;
	}
	return name;
}
