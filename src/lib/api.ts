import { invoke } from '@tauri-apps/api/core';

export type Kind = 'book' | 'comic' | 'other';
export type StockReason = 'purchase' | 'return' | 'adjustment' | 'loss';
export type PriceMode = 'set' | 'amount' | 'percent';
export type Payment = 'cash' | 'card' | 'transfer' | 'other';

export interface Product {
	id: number;
	kind: Kind;
	isbn: string | null;
	barcode: string | null;
	title: string;
	authors: string | null;
	series: string | null;
	issue_number: string | null;
	price_cents: number;
	stock_qty: number;
}

export interface ProductFields {
	kind: Kind;
	isbn?: string | null;
	barcode?: string | null;
	title: string;
	authors?: string | null;
	series?: string | null;
	issue_number?: string | null;
	price_cents: number;
}

export interface NewProduct extends ProductFields {
	initial_stock: number;
}

export interface Filter {
	kind?: Kind | null;
	price_cents?: number | null;
}

export interface Movement {
	id: number;
	qty_delta: number;
	reason: string;
	sale_id: number | null;
	note: string | null;
	created_at: string;
}

export interface BulkChange {
	product_ids: number[];
	mode: PriceMode;
	/** cents for set/amount, basis points for percent (1000 = 10%) */
	value: number;
	round_to_cents?: number | null;
	note?: string | null;
}

export interface PreviewLine {
	product_id: number;
	title: string;
	old_price_cents: number;
	new_price_cents: number;
}

export interface SaleItem {
	product_id: number;
	title: string;
	qty: number;
	unit_price_cents: number;
	line_total_cents: number;
}

export interface Sale {
	id: number;
	status: 'completed' | 'voided';
	payment_method: Payment;
	subtotal_cents: number;
	discount_cents: number;
	total_cents: number;
	note: string | null;
	created_at: string;
	items: SaleItem[];
}

export interface AppInfo {
	version: string;
	schema_version: number;
	product_count: number;
}

export const api = {
	appInfo: () => invoke<AppInfo>('app_info'),
	searchProducts: (query: string, filter?: Filter) =>
		invoke<Product[]>('search_products', { query, filter }),
	findByCode: (code: string) => invoke<Product | null>('find_product_by_code', { code }),
	createProduct: (product: NewProduct) => invoke<Product>('create_product', { product }),
	updateProduct: (id: number, product: ProductFields) =>
		invoke<Product>('update_product', { id, product }),
	adjustStock: (productId: number, delta: number, reason: StockReason, note?: string) =>
		invoke<Product>('adjust_stock', { productId, delta, reason, note }),
	stockMovements: (productId: number) => invoke<Movement[]>('stock_movements', { productId }),
	previewPriceChange: (change: BulkChange) =>
		invoke<PreviewLine[]>('preview_price_change', { change }),
	applyPriceChange: (change: BulkChange) =>
		invoke<{ batch_id: number; changed: number }>('apply_price_change', { change }),
	createSale: (sale: {
		items: { product_id: number; qty: number }[];
		payment_method: Payment;
		discount_cents: number;
		note?: string;
	}) => invoke<Sale>('create_sale', { sale }),
	voidSale: (id: number) => invoke<Sale>('void_sale', { id }),
	salesForDay: (day: string) => invoke<Sale[]>('sales_for_day', { day })
};

/** Local date as YYYY-MM-DD. */
export function today(): string {
	const d = new Date();
	const pad = (n: number) => String(n).padStart(2, '0');
	return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/** SQLite UTC time ("YYYY-MM-DD HH:MM:SS") shown in local time. */
export function localTime(utc: string, withDate = false): string {
	const d = new Date(utc.replace(' ', 'T') + 'Z');
	return withDate
		? d.toLocaleString([], { dateStyle: 'short', timeStyle: 'short' })
		: d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}
