import { invoke } from '@tauri-apps/api/core';

export type Kind = 'book' | 'comic' | 'other';
export type StockReason = 'purchase' | 'return' | 'adjustment' | 'loss';
export type PriceMode = 'set' | 'amount' | 'percent';
export type Payment = 'cash' | 'card' | 'transfer' | 'other';

export type Role = 'author' | 'writer' | 'artist' | 'colorist' | 'cover' | 'translator' | 'other';

export interface Contributor {
	name: string;
	role: Role;
}

export interface Product {
	id: number;
	/** Internal code: a number the app gives each new product. Never typed in; merch has no other code. */
	sku: string | null;
	kind: Kind;
	isbn: string | null;
	barcode: string | null;
	title: string;
	authors: string | null;
	publisher: string | null;
	series: string | null;
	issue_number: string | null;
	volume: string | null;
	edition: string | null;
	variant: string | null;
	is_preorder: boolean;
	price_cents: number;
	stock_qty: number;
}

export interface ProductDetail extends Product {
	series_total: number | null;
	format: string | null;
	pages: number | null;
	/** YYYY-MM-DD */
	release_date: string | null;
	contributors: Contributor[];
	tag_ids: number[];
}

/** An update replaces every field, so always send them all. */
export interface ProductFields {
	kind: Kind;
	isbn: string | null;
	barcode: string | null;
	title: string;
	contributors: Contributor[];
	publisher: string | null;
	series: string | null;
	issue_number: string | null;
	volume: string | null;
	series_total: number | null;
	edition: string | null;
	variant: string | null;
	format: string | null;
	pages: number | null;
	release_date: string | null;
	is_preorder: boolean;
	price_cents: number;
	tag_ids: number[];
	/** Save even if another product has the same ISBN or barcode. */
	allow_shared_code?: boolean;
}

export interface NewProduct extends ProductFields {
	initial_stock: number;
}

export interface Filter {
	kind?: Kind | null;
	price_cents?: number | null;
	publisher_id?: number | null;
	series?: string | null;
	/** Products must have all of these. */
	tag_ids?: number[];
}

export interface ProductPage {
	items: Product[];
	/** All matches, which can be more than `items`. */
	total: number;
}

export interface Tag {
	id: number;
	name: string;
	products: number;
}

export interface TagGroup {
	key: string;
	name: string;
	tags: Tag[];
}

export interface ProductOptions {
	publishers: { id: number; name: string }[];
	series: string[];
	tag_groups: TagGroup[];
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
	/** When the sale really happened: it counts on this day. */
	sold_at: string;
	/** When it was saved. Later than `sold_at` for a sale made offline. */
	created_at: string;
	items: SaleItem[];
}

/** One bulk price change. */
export interface PriceBatch {
	id: number;
	created_at: string;
	mode: PriceMode;
	value: number;
	note: string | null;
	/** The change this one undid. `mode` and `value` mean nothing then. */
	undoes: number | null;
	products: number;
	/** How many of them are back at the price they had before it. */
	back: number;
}

export interface PriceUndoLine {
	product_id: number;
	title: string;
	current_price_cents: number;
	old_price_cents: number;
	/** The price was changed again after the change being undone. */
	changed_after: boolean;
}

/** A stock movement typed by hand. */
export interface ManualMovement {
	id: number;
	title: string;
	qty_delta: number;
	reason: string;
	note: string | null;
	created_at: string;
	undoes: number | null;
	undone: boolean;
}

export interface AppInfo {
	version: string;
	schema_version: number;
	product_count: number;
}

export interface Backup {
	name: string;
	/** UTC, "YYYY-MM-DD HH:MM:SS" */
	created_at: string;
	size: number;
	/** Only in the second folder, not in the app's own one. */
	in_extra: boolean;
}

export interface BackupStatus {
	dir: string;
	/** `extra_at`: when the second folder got its newest backup (UTC). */
	settings: { extra_dir: string | null; extra_at: string | null; keep: number };
	/** Newest first. */
	items: Backup[];
	/** What went wrong with the last automatic backup. */
	auto_error: string | null;
}

export interface BackupMade {
	name: string;
	/** The backup was made, but copying it to the second folder failed. */
	extra_error: string | null;
}

/**
 * Every command that reads or writes the shop's data goes through one entry point in Rust,
 * `handle` (src-tauri/db/src/handle.rs). Arguments are snake_case, as Rust names them.
 */
function call<T>(name: string, args: Record<string, unknown> = {}): Promise<T> {
	return invoke<T>('call', { name, args });
}

export interface NewSale {
	items: { product_id: number; qty: number }[];
	payment_method: Payment;
	discount_cents: number;
	note?: string;
	/** From `newRequestId()`. The same id again returns the sale already saved. */
	request_id: string;
}

export const api = {
	appInfo: () => call<AppInfo>('app_info'),
	searchProducts: (query: string, filter?: Filter) =>
		call<ProductPage>('search_products', { query, filter }),
	matchingProductIds: (query: string, filter?: Filter) =>
		call<number[]>('matching_product_ids', { query, filter }),
	/** Usually one product; variant covers and reprints can share a code. */
	findByCode: (code: string) => call<Product[]>('find_products_by_code', { code }),
	productDetail: (id: number) => call<ProductDetail>('product_detail', { id }),
	productOptions: () => call<ProductOptions>('product_options'),
	createTag: (group: string, name: string) => call<number>('create_tag', { group, name }),
	createProduct: (product: NewProduct) => call<Product>('create_product', { product }),
	updateProduct: (id: number, product: ProductFields) =>
		call<Product>('update_product', { id, product }),
	adjustStock: (productId: number, delta: number, reason: StockReason, note?: string) =>
		call<Product>('adjust_stock', { product_id: productId, delta, reason, note }),
	stockMovements: (productId: number) =>
		call<Movement[]>('stock_movements', { product_id: productId }),
	previewPriceChange: (change: BulkChange) =>
		call<PreviewLine[]>('preview_price_change', { change }),
	applyPriceChange: (change: BulkChange) =>
		call<{ batch_id: number; changed: number }>('apply_price_change', { change }),
	createSale: (sale: NewSale) => call<Sale>('create_sale', { sale }),
	voidSale: (id: number) => call<Sale>('void_sale', { id }),
	salesForDay: (day: string) => call<Sale[]>('sales_for_day', { day }),
	recentSales: () => call<Sale[]>('recent_sales'),
	priceHistory: () => call<PriceBatch[]>('price_history'),
	previewPriceUndo: (id: number) => call<PriceUndoLine[]>('preview_price_undo', { id }),
	/** Prices that changed again later stay, unless `overwrite`. */
	undoPriceChange: (id: number, overwrite: boolean) =>
		call<{ batch_id: number; changed: number }>('undo_price_change', { id, overwrite }),
	stockHistory: () => call<ManualMovement[]>('stock_history'),
	undoStockMovement: (id: number) => call<Product>('undo_stock_movement', { id }),
	// Backups, folders and exports belong to each PC: their own commands, not `call`.
	backupStatus: () => invoke<BackupStatus>('backup_status'),
	createBackup: () => invoke<BackupMade>('create_backup'),
	/** Backs up the current data first, and returns that backup. */
	restoreBackup: (b: Backup) =>
		invoke<BackupMade>('restore_backup', { name: b.name, inExtra: b.in_extra }),
	setBackupKeep: (keep: number) => invoke<void>('set_backup_keep', { keep }),
	/** Opens a folder dialog. False when it is closed without picking one. */
	pickBackupFolder: () => invoke<boolean>('pick_backup_folder'),
	clearBackupFolder: () => invoke<void>('clear_backup_folder'),
	/** The folder with the new spreadsheets. Null when the folder dialog is closed. */
	exportSheets: () => invoke<string | null>('export_sheets')
};

/** A new random id (UUID v4) for a sale, so a sale sent twice is saved once. */
export function newRequestId(): string {
	if (typeof crypto.randomUUID === 'function') return crypto.randomUUID();
	// randomUUID needs a secure context; getRandomValues works everywhere.
	const b = crypto.getRandomValues(new Uint8Array(16));
	b[6] = (b[6] & 0x0f) | 0x40;
	b[8] = (b[8] & 0x3f) | 0x80;
	const h = Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('');
	return `${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20)}`;
}

/** True when a save was refused only because another product has the same code. */
export function isSharedCodeError(error: unknown): boolean {
	return String(error).endsWith('ya usa este código');
}

/** Local date as YYYY-MM-DD. */
export function today(): string {
	const d = new Date();
	const pad = (n: number) => String(n).padStart(2, '0');
	return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/** Whole days since a SQLite UTC time. */
export function daysSince(utc: string, now = Date.now()): number {
	return Math.floor((now - Date.parse(utc.replace(' ', 'T') + 'Z')) / 86_400_000);
}

/** SQLite UTC time ("YYYY-MM-DD HH:MM:SS") shown in local time. */
export function localTime(utc: string, withDate = false): string {
	const d = new Date(utc.replace(' ', 'T') + 'Z');
	return withDate
		? d.toLocaleString('es-AR', { dateStyle: 'short', timeStyle: 'short', hourCycle: 'h23' })
		: d.toLocaleTimeString('es-AR', { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' });
}
