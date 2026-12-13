import { invoke } from '@tauri-apps/api/core';

export type Kind = 'book' | 'comic' | 'other';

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

export interface NewProduct {
	kind: Kind;
	isbn?: string;
	barcode?: string;
	title: string;
	authors?: string;
	series?: string;
	issue_number?: string;
	price_cents: number;
	initial_stock: number;
}

export interface AppInfo {
	version: string;
	schema_version: number;
	product_count: number;
}

export const api = {
	appInfo: () => invoke<AppInfo>('app_info'),
	searchProducts: (query: string) => invoke<Product[]>('search_products', { query }),
	createProduct: (product: NewProduct) => invoke<Product>('create_product', { product })
};
