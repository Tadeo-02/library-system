import { invoke } from '@tauri-apps/api/core';

export type Kind = 'book' | 'comic' | 'other';
export type StockReason = 'purchase' | 'return' | 'adjustment' | 'loss';
export type PriceMode = 'set' | 'amount' | 'percent';
/** `import`: the prices of a publisher's list, each product its own (prices rules 16 to 22). */
export type PriceBatchMode = PriceMode | 'import';
/** `web`: a preorder paid on the website, sold at pickup (sales rules 24 and 25). Never a second method. */
export type Payment = 'cash' | 'card' | 'transfer' | 'other' | 'web';

/** The money of one month: the sum of its days in Ventas. `web_cents` is part of `total_cents`. */
export interface MonthSales {
	/** 1 to 12. */
	month: number;
	sales: number;
	returned_cents: number;
	web_cents: number;
	total_cents: number;
}

/** What a product sold in a period, less returns and discounts (docs/negocio/reports.md, rules 7 to 15). */
export interface BestSeller {
	/** As it is now, with its stock. */
	product: Product;
	qty: number;
	total_cents: number;
}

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
	/** Inactive products are hidden, never deleted (catalog rule 27). */
	active: boolean;
}

/** A product just loaded. `reactivated`: it was an inactive size, made active again (catalog rule 29). */
export interface LoadedProduct extends Product {
	reactivated: boolean;
}

export interface ProductDetail extends Product {
	series_total: number | null;
	format: string | null;
	pages: number | null;
	/** YYYY-MM-DD */
	release_date: string | null;
	/** 0 means "no cost". Only in the form, never in lists (prices rule 14). */
	cost_cents: number;
	contributors: Contributor[];
	tag_ids: number[];
}

/** An update replaces every field, so always send them all. */
export interface ProductFields {
	kind: Kind;
	/**
	 * Internal code typed in, e.g. the one from the old system (catalog rule 9). Empty: the next number when
	 * creating, unchanged when editing.
	 */
	sku: string | null;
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
	/** 0 means "no cost" (prices rules 11 and 12). */
	cost_cents: number;
	tag_ids: number[];
	/** Save even if another product has the same ISBN or barcode. */
	allow_shared_code?: boolean;
}

export interface NewProduct extends ProductFields {
	initial_stock: number;
}

/** One size for `addSizes` (catalog rule 16). */
export interface NewSize {
	variant: string;
	initial_stock: number;
}

export interface Filter {
	kind?: Kind | null;
	price_cents?: number | null;
	publisher_id?: number | null;
	series?: string | null;
	/** Products must have all of these. */
	tag_ids?: number[];
	/** Only the inactive products, instead of only the active ones (catalog rule 30). */
	inactive?: boolean;
}

export interface ProductPage {
	items: Product[];
	/** All matches, which can be more than `items`. */
	total: number;
}

export interface Tag {
	id: number;
	name: string;
	/** Active products with this tag. */
	products: number;
	/** Only a category can be inactive (catalog rule 23): new products can't take it. */
	active: boolean;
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
	/** A purchase's total cost. Null for older purchases and other movements. */
	cost_cents: number | null;
}

export interface BulkChange {
	product_ids: number[];
	mode: PriceMode;
	/** cents for set/amount, basis points for percent (1000 = 10%) */
	value: number;
	note?: string | null;
}

export interface PreviewLine {
	product_id: number;
	title: string;
	old_price_cents: number;
	new_price_cents: number;
}

export interface SaleItem {
	/** The line's own number, to return it. */
	id: number;
	product_id: number;
	title: string;
	qty: number;
	/** Units that came back. */
	returned_qty: number;
	unit_price_cents: number;
	/** Off the whole line. */
	discount_cents: number;
	/** Already less `discount_cents`. */
	line_total_cents: number;
}

/** The second method of a sale paid with two (sales rule 10). */
export interface SecondPayment {
	method: Payment;
	cents: number;
}

export interface Sale {
	id: number;
	status: 'completed' | 'voided';
	/** With a second payment, this one paid the rest of the total. */
	payment_method: Payment;
	second_payment: SecondPayment | null;
	subtotal_cents: number;
	discount_cents: number;
	total_cents: number;
	/** Given back in returns. `total_cents` doesn't change. */
	returned_cents: number;
	note: string | null;
	/** When the sale really happened: it counts on this day. */
	sold_at: string;
	/** When it was saved. Later than `sold_at` for a sale made offline. */
	created_at: string;
	items: SaleItem[];
	/** The sale whose products were exchanged for these ones (sales rule 31). */
	exchange_of: number | null;
	/** Online mode: still in this PC's queue ("Por enviar"). It has no number yet: `id` is 0. */
	pending: boolean;
}

/** Units of a sale to give back (sales rules 12 and 13). `damaged`: they leave the stock as a loss (rule 29). */
export interface NewReturn {
	sale_id: number;
	items: { item_id: number; qty: number; damaged: boolean }[];
	payment_method: Payment;
}

/** Products brought back and the ones taken instead, at today's prices (sales rules 31 to 34). */
export interface NewExchange {
	new_return: NewReturn;
	items: { product_id: number; qty: number }[];
	/** How the customer pays the difference. Null when there is nothing to pay. */
	payment_method: Payment | null;
	/** What the screen shows: above 0 the customer pays it. Refused if a price changed since. */
	difference_cents: number;
	/** From `newRequestId()`. The same id again returns the exchange already saved. */
	request_id: string;
}

/** A return, on the day it was made. */
export interface SaleReturn {
	id: number;
	sale_id: number;
	payment_method: Payment;
	total_cents: number;
	created_at: string;
	items: { title: string; qty: number; amount_cents: number }[];
}

export interface NewSaleItem {
	product_id: number;
	qty: number;
	/** Off the whole line, not per unit (sales rule 9). */
	discount_cents: number;
}

/** A sale made at a fair, loaded later from its sheet (sales rules 17 to 21). */
export interface NewLateSale {
	/** From `dayStartUtc`: when the fair's day started here, in UTC. */
	day_start: string;
	items: NewSaleItem[];
	payment_method: Payment;
	second_payment: SecondPayment | null;
	discount_cents: number;
	note?: string;
	request_id: string;
}

/** A publisher's price list as the PC read it: rows of text per sheet (prices rules 16 and 17). */
export interface PriceListFile {
	file_name: string;
	sheets: { name: string; rows: string[][] }[];
}

/** A product a row of the list matched (prices rules 18 to 22). `row` counts the rows sent, from 0. */
export interface ImportLine {
	row: number;
	product_id: number;
	title: string;
	kind: Kind;
	code: string;
	old_price_cents: number;
	list_price_cents: number;
	/** The list's price, merch rounded to $ 100. */
	new_price_cents: number;
	/** Other products have the same code, e.g. variant covers. */
	shared: boolean;
}

export interface ImportPreview {
	lines: ImportLine[];
	/** Products that already have the list's price. */
	unchanged: number;
	/** Rows sent whose code is in no product. */
	missing: number[];
	/** Rows sent with a code a spreadsheet rounded. */
	rounded: number[];
	/** Rows sent that give a product two different prices. */
	repeated: number[];
	/** Rows sent with a price of $ 0. */
	zero: number[];
}

/** One bulk price change. */
export interface PriceBatch {
	id: number;
	created_at: string;
	mode: PriceBatchMode;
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
	items: NewSaleItem[];
	payment_method: Payment;
	second_payment: SecondPayment | null;
	discount_cents: number;
	note?: string;
	/** From `newRequestId()`. The same id again returns the sale already saved. */
	request_id: string;
	/** Only with `web`, from `dayStartUtc`: the day the customer paid on the website (sales rule 24). */
	paid_day_start?: string;
}

/** Online mode on this PC (decision 0009). */
export interface ConnectionStatus {
	online: boolean;
	paired: boolean;
	server_url: string | null;
	device_name: string | null;
	/** The last talk with the server worked. */
	connected: boolean;
	/** UTC. */
	last_sync_at: string | null;
	/** Sales waiting to be sent. */
	pending: number;
	/** Sales the server couldn't save, set aside. */
	problems: number;
	error: string | null;
	update_needed: boolean;
	/** The other PCs. `stale`: no sync for 10 minutes or more (stock rule 14). */
	others: { name: string; last_sync_at: string | null; stale: boolean }[];
}

/** The app lock (docs/negocio/access.md): one shared password per PC. */
export interface LockStatus {
	has_password: boolean;
	locked: boolean;
	/** Seconds before the next try, after 5 wrong ones in a row. */
	wait_seconds: number;
}

/** A sale the server couldn't save (sales rule 27). */
export interface ProblemSale extends Sale {
	/** Its place in the queue, to send it again. */
	queue_id: number;
	problem: string;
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
	/** On all its products at once (catalog rule 15). */
	renameCategory: (id: number, name: string) => call<void>('rename_category', { id, name }),
	setCategoryActive: (id: number, active: boolean) =>
		call<void>('set_category_active', { id, active }),
	createProduct: (product: NewProduct) => call<LoadedProduct>('create_product', { product }),
	/** Nothing else changes, its stock neither (catalog rule 27). */
	setProductActive: (id: number, active: boolean) =>
		call<Product>('set_product_active', { id, active }),
	previewPriceImport: (rows: { code: string; price_cents: number }[]) =>
		call<ImportPreview>('preview_price_import', { rows }),
	/** All or nothing; `note` is the file's name (prices rule 20). */
	applyPriceImport: (prices: { product_id: number; price_cents: number }[], note: string) =>
		call<{ batch_id: number; changed: number }>('apply_price_import', { prices, note }),
	updateProduct: (id: number, product: ProductFields) =>
		call<Product>('update_product', { id, product }),
	/**
	 * Other sizes of a merch item, each a new product copied from it (catalog rules 16 to 19), or an inactive
	 * one brought back (rule 29). All or none.
	 */
	addSizes: (id: number, sizes: NewSize[]) => call<LoadedProduct[]>('add_sizes', { id, sizes }),
	/**
	 * A purchase needs its total cost (stock rule 13), and may carry when its real day started here, in UTC,
	 * if it was sold at a fair (sales rule 18). Other reasons take neither.
	 */
	adjustStock: (
		productId: number,
		delta: number,
		reason: StockReason,
		note?: string,
		costCents?: number,
		dayStart?: string
	) =>
		call<Product>('adjust_stock', {
			product_id: productId,
			delta,
			reason,
			note,
			cost_cents: costCents,
			day_start: dayStart
		}),
	stockMovements: (productId: number) =>
		call<Movement[]>('stock_movements', { product_id: productId }),
	previewPriceChange: (change: BulkChange) =>
		call<PreviewLine[]>('preview_price_change', { change }),
	applyPriceChange: (change: BulkChange) =>
		call<{ batch_id: number; changed: number }>('apply_price_change', { change }),
	/** `allowShort`: online mode, the clerk confirmed a sale the copy says has no stock (sales rule 14). */
	createSale: (sale: NewSale, allowShort = false) =>
		call<Sale>('create_sale', { sale, allow_short: allowShort }),
	/** Takes the prices of that day and adds missing stock first. In online mode it needs the connection. */
	createLateSale: (sale: NewLateSale) => call<Sale>('create_late_sale', { sale }),
	/** The prices a fair sale of that day would take. */
	pricesOnDay: (dayStart: string, productIds: number[]) =>
		call<{ product_id: number; price_cents: number }[]>('prices_on_day', {
			day_start: dayStart,
			product_ids: productIds
		}),
	voidSale: (id: number) => call<Sale>('void_sale', { id }),
	salesForDay: (day: string) => call<Sale[]>('sales_for_day', { day }),
	/** The money a return would give back. Saves nothing. */
	previewReturn: (r: NewReturn) =>
		call<{ total_cents: number }>('preview_return', { new_return: r }),
	createReturn: (r: NewReturn) => call<Sale>('create_return', { new_return: r }),
	/** The return and the new sale together, all or nothing. Gives the new sale. */
	createExchange: (exchange: NewExchange) => call<Sale>('create_exchange', { exchange }),
	/** Returns made that day, whatever the day of their sale. */
	returnsForDay: (day: string) => call<SaleReturn[]>('returns_for_day', { day }),
	/** The 12 months of a year (docs/negocio/reports.md). */
	salesByMonth: (year: number) => call<MonthSales[]>('sales_by_month', { year }),
	/** The products with the most units sold in a month, or in the year without one. */
	bestSellers: (year: number, month: number | null, kind: Kind | null) =>
		call<BestSeller[]>('best_sellers', { year, month, kind }),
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
	/** Opens a file dialog and reads the list. Null when it is closed without picking one. */
	openPriceList: () => invoke<PriceListFile | null>('open_price_list'),
	/** Opens a folder dialog. False when it is closed without picking one. */
	pickBackupFolder: () => invoke<boolean>('pick_backup_folder'),
	clearBackupFolder: () => invoke<void>('clear_backup_folder'),
	/** The folder with the new spreadsheets. Null when the folder dialog is closed. */
	exportSheets: () => invoke<string | null>('export_sheets'),
	// Online mode belongs to each PC too.
	connectionStatus: () => invoke<ConnectionStatus>('connection_status'),
	pairWithServer: (serverUrl: string, deviceName: string, code: string) =>
		invoke<void>('pair_with_server', { serverUrl, deviceName, code }),
	/** Backs up this PC's data, then replaces it with the server's. */
	goOnline: () => invoke<void>('go_online'),
	goLocal: () => invoke<void>('go_local'),
	problemSales: () => invoke<ProblemSale[]>('problem_sales'),
	retryProblemSale: (id: number) => invoke<void>('retry_problem_sale', { id }),
	// The app lock. These work while the app is locked; every other command refuses.
	lockStatus: () => invoke<LockStatus>('lock_status'),
	/** Returns the recovery code, shown once. */
	createPassword: (password: string) => invoke<string>('create_password', { password }),
	unlock: (password: string) => invoke<void>('unlock', { password }),
	closeSession: () => invoke<void>('close_session'),
	changePassword: (current: string, newPassword: string) =>
		invoke<void>('change_password', { current, new: newPassword }),
	/** Returns the new recovery code: the one typed stops working. */
	recoverPassword: (code: string, newPassword: string) =>
		invoke<string>('recover_password', { code, new: newPassword })
};

/** Online mode: the copy says there isn't enough stock, and the clerk may sell anyway (sales rule 14). */
export const SHORT_STOCK = 'El sistema dice que no hay stock. ¿Vender igual?';

export function isShortStockError(error: unknown): boolean {
	return String(error) === SHORT_STOCK;
}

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

const pad = (n: number) => String(n).padStart(2, '0');

/** The local day ("YYYY-MM-DD") of a SQLite UTC time. */
export function localDay(utc: string): string {
	const d = new Date(utc.replace(' ', 'T') + 'Z');
	return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/** When a local day ("YYYY-MM-DD") starts, as a SQLite UTC time. The server may be in another time zone. */
export function dayStartUtc(day: string): string {
	const [y, m, d] = day.split('-').map(Number);
	return new Date(y, m - 1, d).toISOString().slice(0, 19).replace('T', ' ');
}

/** When a sale was loaded, if that was on a later day than the one it counts on (sales rule 19). */
export function loadedLater(s: Pick<Sale, 'sold_at' | 'created_at'>): string | null {
	return localDay(s.created_at) > localDay(s.sold_at) ? localTime(s.created_at, true) : null;
}

/** SQLite UTC time ("YYYY-MM-DD HH:MM:SS") shown in local time. */
export function localTime(utc: string, withDate = false): string {
	const d = new Date(utc.replace(' ', 'T') + 'Z');
	return withDate
		? d.toLocaleString('es-AR', { dateStyle: 'short', timeStyle: 'short', hourCycle: 'h23' })
		: d.toLocaleTimeString('es-AR', { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' });
}
