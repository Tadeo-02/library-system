import type { Contributor, Filter, Kind, LoadedProduct, Product, Tag } from './api.ts';

/** "Akira Vol. 3", "Saga #12", or just the series. */
export function seriesLabel(p: Pick<Product, 'series' | 'issue_number' | 'volume'>): string {
	const number = p.issue_number ? `#${p.issue_number}` : p.volume ? `Vol. ${p.volume}` : '';
	return [p.series, number].filter(Boolean).join(' ');
}

/** Edition and variant, unless the title already says it. Tells apart products that share a code. */
export function editionLabel(p: Pick<Product, 'title' | 'edition' | 'variant'>): string {
	return [p.edition, p.variant].filter((s) => s && !hasWords(p.title, s)).join(' · ');
}

/** Whether `text` has `words` as whole words, case ignored: "Remera Batman" doesn't have the size "M". */
function hasWords(text: string, words: string): boolean {
	const escaped = words.trim().replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
	return new RegExp(`(^|[^\\p{L}\\p{N}])${escaped}($|[^\\p{L}\\p{N}])`, 'iu').test(text);
}

/** Sizes typed as "S, M, L" (catalog rule 16). Empty ones, as from a comma left at the end, are dropped. */
export function parseSizes(text: string): string[] {
	return text
		.split(',')
		.map((s) => s.trim())
		.filter(Boolean);
}

/** What to say after "Agregar talles": which sizes are new and which were inactive (catalog rule 29). */
export function sizesNotice(
	added: Pick<LoadedProduct, 'variant' | 'sku' | 'stock_qty' | 'reactivated'>[]
): string {
	const fresh = added.filter((p) => !p.reactivated).map((p) => p.variant);
	const said = added
		.filter((p) => p.reactivated)
		.map(
			(p) =>
				`Se reactivó el talle ${p.variant}, que estaba desactivado: código interno ${p.sku}, ${p.stock_qty} en stock.`
		);
	if (fresh.length === 1) said.unshift(`Se agregó el talle ${fresh[0]}.`);
	else if (fresh.length) said.unshift(`Se agregaron ${fresh.length} talles: ${fresh.join(', ')}.`);
	return said.join(' ');
}

/** Contributors to edit. Older products only have the author text, "Moore; Gibbons". */
export function editableContributors(contributors: Contributor[], authors: string | null) {
	if (contributors.length) return contributors.map((c) => ({ ...c }));
	return (authors ?? '')
		.split(';')
		.map((name) => ({ name: name.trim(), role: 'author' as const }))
		.filter((c) => c.name);
}

/** What the filter bar holds. Empty string means "any". */
export interface FilterChoice {
	query: string;
	kind: Kind | '';
	publisher: number | '';
	series: string;
	/** Chosen tag id per group key. */
	tags: Record<string, number | ''>;
}

export function noFilters(): FilterChoice {
	return { query: '', kind: '', publisher: '', series: '', tags: {} };
}

/** Tag groups for merch (kind `other`). Its form and filters show only these. */
export const MERCH_GROUPS = ['category', 'brand', 'character'];

/** Tags a product can take: not the ones it has, nor an inactive category unless it was saved with it (rule 24). */
export function tagsToOffer(tags: Tag[], picked: number[], saved: number[]): Tag[] {
	return tags.filter((t) => !picked.includes(t.id) && (t.active || saved.includes(t.id)));
}

/** What the filters ask for. A filter that the screen hides for the kind picked doesn't count. */
export function toFilter(c: FilterChoice): Filter {
	const merch = c.kind === 'other';
	const shown = (group: string) =>
		merch ? MERCH_GROUPS.includes(group) : group !== 'category' || c.kind === '';
	return {
		kind: c.kind || null,
		publisher_id: (!merch && c.publisher) || null,
		series: (!merch && c.series) || null,
		tag_ids: Object.entries(c.tags)
			.filter(([group, id]) => id !== '' && shown(group))
			.map(([, id]) => id as number)
	};
}
