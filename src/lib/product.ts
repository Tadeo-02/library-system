import type { Contributor, Filter, Kind, Product } from './api.ts';

/** "Akira Vol. 3", "Saga #12", or just the series. */
export function seriesLabel(p: Pick<Product, 'series' | 'issue_number' | 'volume'>): string {
	const number = p.issue_number ? `#${p.issue_number}` : p.volume ? `Vol. ${p.volume}` : '';
	return [p.series, number].filter(Boolean).join(' ');
}

/** Edition and variant, unless the title already says it. Tells apart products that share a code. */
export function editionLabel(p: Pick<Product, 'title' | 'edition' | 'variant'>): string {
	const title = p.title.toLowerCase();
	return [p.edition, p.variant].filter((s) => s && !title.includes(s.toLowerCase())).join(' · ');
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

export function toFilter(c: FilterChoice): Filter {
	return {
		kind: c.kind || null,
		publisher_id: c.publisher || null,
		series: c.series || null,
		tag_ids: Object.values(c.tags).filter((id) => id !== '')
	};
}
