import { describe, expect, it } from 'vitest';
import { columnName, findColumns, headerAbove, listRows } from './price-list.ts';
import { handOver, takeOver } from './price-list-file.ts';

const list = [
	['Editorial de prueba', '', '', ''],
	['Lista de aumentos - diciembre', '', '', ''],
	[],
	['ISBN', 'Título', 'PVP anterior', 'PVP nuevo'],
	['9789877245585', 'Saga 1', '10000', '11500.50'],
	['978-84-1000-701-7', 'Akira 1', '', '$ 12.500,00'],
	['', 'Subtotal', '', ''],
	['9789871234567', 'Batman', '9000', 'consultar']
];

describe('price list', () => {
	it('finds the header under the title rows and takes the new price', () => {
		expect(findColumns(list)).toEqual({ header: 3, code: 0, price: 3, title: 1 });
	});

	it('takes the last price that is not old, or the one that says it is new', () => {
		expect(findColumns([['Código', 'Descripción', 'Precio', 'Precio sin IVA']])).toEqual({
			header: 0,
			code: 0,
			price: 2,
			title: 1
		});
		expect(findColumns([['EAN', 'PVP actual', 'PVP anterior']])?.price).toBe(1);
		expect(findColumns([['Cód.', 'Costo', 'PVP']])?.price).toBe(2);
		expect(findColumns([['EAN13', 'Precio']])?.code).toBe(0);
		expect(findColumns([['ISBN-13', 'Precio']])?.code).toBe(0);
	});

	it('gives up when there is no code or price column', () => {
		expect(
			findColumns([
				['Título', 'Autor'],
				['Saga', 'Vaughan']
			])
		).toBeNull();
		expect(findColumns([['ISBN', 'Costo']])).toBeNull();
	});

	it("reads each row with a code, and a price it can't read as null", () => {
		const cols = findColumns(list)!;
		expect(listRows(list, cols)).toEqual([
			{ row: 4, code: '9789877245585', title: 'Saga 1', price_cents: 1_150_050 },
			{ row: 5, code: '978-84-1000-701-7', title: 'Akira 1', price_cents: 1_250_000 },
			{ row: 7, code: '9789871234567', title: 'Batman', price_cents: null }
		]);
	});

	it('starts at the first product when the clerk picks the columns', () => {
		const odd = [['Editorial 2027'], ['Artículo', 'Valor'], ['978-84-1000-701-7', 'consultar']];
		expect(headerAbove(odd, 0, 1)).toBe(1);
		expect(headerAbove([['9.78E+12', '9000']], 0, 1)).toBe(-1); // no header: the first row counts
		expect(headerAbove([['Artículo', 'Valor']], 0, 1)).toBe(-1);
	});

	it('never leaves out a row that may be a product', () => {
		const start = (code: string, price: string) =>
			headerAbove(
				[
					['Artículo', 'Valor'],
					[code, price],
					['9789871234567', '9000']
				],
				0,
				1
			);
		expect(start('9789877245585 (nuevo)', '')).toBe(0);
		expect(start('9789877245585*', 'consultar')).toBe(0);
		expect(start('A12', 'consultar')).toBe(0);
		expect(start('BATMAN', '$ 9.000')).toBe(0);
		expect(start('12345', '')).toBe(0);
	});

	it('hands the opened file to the import screen once', () => {
		const file = { file_name: 'lista.xlsx', sheets: [] };
		handOver(file);
		expect(takeOver()).toBe(file);
		expect(takeOver()).toBeNull();
	});

	it('names columns like a spreadsheet', () => {
		expect([0, 1, 25, 26, 27, 51, 52].map(columnName)).toEqual([
			'A',
			'B',
			'Z',
			'AA',
			'AB',
			'AZ',
			'BA'
		]);
	});
});
