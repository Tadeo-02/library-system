import { describe, expect, it } from 'vitest';
import { columnName, findColumns, listRows } from './price-list.ts';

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
