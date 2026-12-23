import type { Product } from './api.ts';

/** A product for unit tests, with only the fields that matter filled in. */
export function testProduct(fields: Partial<Product> = {}): Product {
	return {
		id: 1,
		kind: 'comic',
		sku: null,
		isbn: null,
		barcode: null,
		title: 'Test',
		authors: null,
		publisher: null,
		series: null,
		issue_number: null,
		volume: null,
		edition: null,
		variant: null,
		is_preorder: false,
		price_cents: 0,
		stock_qty: 0,
		active: true,
		...fields
	};
}
