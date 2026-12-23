import { describe, expect, it } from 'vitest';
import {
	editableContributors,
	editionLabel,
	noFilters,
	parseSizes,
	seriesLabel,
	sizesNotice,
	tagsToOffer,
	toFilter
} from './product.ts';
import { testProduct } from './testing.ts';

it('offers an inactive category only to a product saved with it', () => {
	const tag = (id: number, active: boolean) => ({ id, name: `T${id}`, products: 0, active });
	const tags = [tag(1, true), tag(2, false), tag(3, true)];
	expect(tagsToOffer(tags, [1], []).map((t) => t.id)).toEqual([3]);
	expect(tagsToOffer(tags, [], [2]).map((t) => t.id)).toEqual([1, 2, 3]);
});

it('says which sizes are new and which were brought back', () => {
	const size = (variant: string, reactivated = false) => ({
		variant,
		sku: '12',
		stock_qty: 3,
		reactivated
	});
	const back = 'Se reactivó el talle L, que estaba desactivado: código interno 12, 3 en stock.';
	expect(sizesNotice([size('M')])).toBe('Se agregó el talle M.');
	expect(sizesNotice([size('S'), size('M')])).toBe('Se agregaron 2 talles: S, M.');
	expect(sizesNotice([size('L', true)])).toBe(back);
	expect(sizesNotice([size('M'), size('L', true)])).toBe(`Se agregó el talle M. ${back}`);
});

describe('product labels', () => {
	it('shows issue and volume numbers', () => {
		expect(seriesLabel(testProduct({ series: 'Saga', issue_number: '12' }))).toBe('Saga #12');
		expect(seriesLabel(testProduct({ series: 'Akira', volume: '3' }))).toBe('Akira Vol. 3');
		expect(seriesLabel(testProduct({ series: 'Akira' }))).toBe('Akira');
		expect(seriesLabel(testProduct())).toBe('');
	});

	it('does not repeat an edition the title already has', () => {
		const p = testProduct({
			title: 'Watchmen (2DA EDICIÓN)',
			edition: '2da edición',
			variant: 'Variante 2'
		});
		expect(editionLabel(p)).toBe('Variante 2');
	});

	it('shows a size even when its letter is inside the title', () => {
		expect(editionLabel(testProduct({ title: 'Remera Batman', variant: 'M' }))).toBe('M');
		expect(editionLabel(testProduct({ title: 'Remera Batman (M)', variant: 'm' }))).toBe('');
		expect(editionLabel(testProduct({ title: 'Saga Deluxe', variant: 'Lux' }))).toBe('Lux');
	});

	it('reads a list of sizes separated by commas', () => {
		expect(parseSizes(' S, M ,Negra L, ')).toEqual(['S', 'M', 'Negra L']);
		expect(parseSizes(' , ')).toEqual([]);
	});
});

describe('editableContributors', () => {
	it('splits the old author text only when there are no contributors', () => {
		expect(editableContributors([], 'Moore, Alan; Gibbons, Dave; ')).toEqual([
			{ name: 'Moore, Alan', role: 'author' },
			{ name: 'Gibbons, Dave', role: 'author' }
		]);
		expect(editableContributors([{ name: 'Otomo', role: 'artist' }], 'Other')).toEqual([
			{ name: 'Otomo', role: 'artist' }
		]);
		expect(editableContributors([], null)).toEqual([]);
	});
});

describe('toFilter', () => {
	it('drops everything set to "any"', () => {
		expect(toFilter(noFilters())).toEqual({
			kind: null,
			publisher_id: null,
			series: null,
			tag_ids: []
		});
		const c = { ...noFilters(), series: 'Akira', tags: { type: 4, brand: '' as const, age: 9 } };
		expect(toFilter(c)).toMatchObject({ series: 'Akira', tag_ids: [4, 9] });
	});

	it('leaves out the filters hidden for the kind picked', () => {
		const tags = { category: 1, brand: 2, line: 3 };
		const c = { ...noFilters(), publisher: 5, series: 'Akira', tags };
		expect(toFilter({ ...c, kind: 'other' })).toMatchObject({
			publisher_id: null,
			series: null,
			tag_ids: [1, 2]
		});
		expect(toFilter({ ...c, kind: 'comic' })).toMatchObject({ publisher_id: 5, tag_ids: [2, 3] });
		expect(toFilter(c).tag_ids).toEqual([1, 2, 3]);
	});
});
