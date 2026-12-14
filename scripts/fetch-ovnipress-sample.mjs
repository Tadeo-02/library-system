// Collects a sample of public product facts from the Ovnipress store, for local testing only.
//
//   node scripts/fetch-ovnipress-sample.mjs --raw /tmp/ovni.jsonl --out seed/ovnipress-sample.json --limit 1000
//   node scripts/fetch-ovnipress-sample.mjs --raw /tmp/ovni.jsonl --out seed/ovnipress-sample.json --parse-only
//
// One request at a time, at least 1.1 s apart, product pages only (allowed by the store's
// robots.txt and agents.md). The raw file keeps page excerpts so an interrupted run can resume
// and parsing can be redone without new requests. It contains store descriptions: never commit it.
// The output holds facts only, no descriptions or images.
import fs from 'node:fs';
import path from 'node:path';
import { parseArgs } from 'node:util';

const { values: args } = parseArgs({
	options: {
		raw: { type: 'string' },
		out: { type: 'string' },
		limit: { type: 'string', default: '1000' },
		'parse-only': { type: 'boolean', default: false }
	}
});
if (!args.raw || !args.out) {
	console.error('Usage: --raw <file.jsonl> --out <file.json> [--limit n] [--parse-only]');
	process.exit(1);
}

const BASE = 'https://www.ovnipress.net';
const HEADERS = { 'User-Agent': 'Mozilla/5.0 (compatible; catalog-research/1.0)' };
const DELAY_MS = 1100;
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function get(url) {
	for (let attempt = 1; attempt <= 4; attempt++) {
		await sleep(DELAY_MS * attempt ** 2);
		try {
			const res = await fetch(url, { headers: HEADERS, signal: AbortSignal.timeout(30_000) });
			if (res.ok) return await res.text();
			if (res.status === 404 || res.status === 410) return null;
			if (res.status === 401 || res.status === 403) throw new Error(`refused (${res.status})`);
			console.error(`${res.status} ${url}`);
		} catch (err) {
			if (String(err.message).startsWith('refused')) throw err;
			console.error(`${err.message} ${url}`);
		}
	}
	return null;
}

function excerpt(url, html) {
	const crumbs = [];
	for (const [, json] of html.matchAll(
		/<script type="application\/ld\+json"[^>]*>(.*?)<\/script>/gs
	)) {
		const names = json
			.match(/"BreadcrumbList".*?\]/s)?.[0]
			.matchAll(/"name":\s*("(?:[^"\\]|\\.)*")/g);
		if (names) crumbs.push(...[...names].map((m) => JSON.parse(m[1])));
	}
	const start = html.search(/class="product-description user-content"/);
	return {
		url,
		fetched_at: new Date().toISOString(),
		crumbs,
		variants: JSON.parse(html.match(/LS\.variants\s*=\s*(\[.*?\]);\s*$/ms)?.[1] ?? '[]'),
		tags: html.match(/LS\.product\s*=\s*\{.*?tags\s*:\s*\[(.*?)\]/s)?.[1].trim() ?? '',
		brand: html.match(/LS\.product\s*=\s*\{.*?brand\s*:\s*'(.*?)'/s)?.[1] ?? '',
		description: start < 0 ? '' : html.slice(html.indexOf('>', start) + 1).split('</div>')[0]
	};
}

function readRaw() {
	if (!fs.existsSync(args.raw)) return [];
	return fs.readFileSync(args.raw, 'utf8').split('\n').filter(Boolean).map(JSON.parse);
}

if (!args['parse-only']) {
	const sitemap = await get(`${BASE}/sitemap.xml`);
	if (!sitemap) throw new Error('Could not read the sitemap');
	const urls = [...sitemap.matchAll(/<loc>([^<]+)<\/loc>/g)]
		.map((m) => m[1])
		.filter((u) => u.startsWith(`${BASE}/productos/`) && u !== `${BASE}/productos/`);
	// Spread evenly over the sitemap (oldest to newest) so every era and line is represented.
	const limit = Math.min(Number(args.limit), urls.length);
	const picked = Array.from(
		{ length: limit },
		(_, i) => urls[Math.floor((i * urls.length) / limit)]
	);
	const done = new Set(readRaw().map((r) => r.url));
	console.log(
		`${urls.length} products in the sitemap, ${limit} picked, ${done.size} already fetched`
	);
	let n = 0;
	for (const url of picked.filter((u) => !done.has(u))) {
		const html = await get(url);
		if (html) fs.appendFileSync(args.raw, JSON.stringify(excerpt(url, html)) + '\n');
		if (++n % 50 === 0) console.log(`${n} fetched`);
	}
}

const ENTITIES = {
	amp: '&',
	lt: '<',
	gt: '>',
	quot: '"',
	apos: "'",
	nbsp: ' ',
	ntilde: 'ñ',
	uuml: 'ü'
};
const ACCENTS = { acute: '́', grave: '̀', uml: '̈', circ: '̂', tilde: '̃' };
function decode(text) {
	return text
		.replace(/&#x([\da-f]+);/gi, (_, n) => String.fromCodePoint(parseInt(n, 16)))
		.replace(/&#(\d+);/g, (_, n) => String.fromCodePoint(Number(n)))
		.replace(/&([a-z])(acute|grave|uml|circ|tilde);/gi, (_, c, a) =>
			(c + ACCENTS[a.toLowerCase()]).normalize('NFC')
		)
		.replace(/&(\w+);/g, (m, name) => ENTITIES[name.toLowerCase()] ?? m)
		.replace(/&(bull|middot);/g, '•')
		.replace(/&(ndash|mdash|minus);/g, '-');
}
const squash = (text) => text.replace(/\s+/g, ' ').trim();
const toLines = (html) =>
	decode(html.replace(/<(?:br|\/p|\/div|\/li|\/h\d)[^>]*>/gi, '\n').replace(/<[^>]+>/g, ''))
		.split('\n')
		.map(squash)
		.filter(Boolean);

function validEan(code) {
	if (!/^\d{13}$/.test(code)) return false;
	return [...code].reduce((sum, d, i) => sum + d * (i % 2 ? 3 : 1), 0) % 10 === 0;
}
const isIsbn = (code) => validEan(code) && /^97[89]/.test(code);

const NUMBER =
	/\s*[-:,]?\s*\(?\b(?:vol(?:umen)?\b\.?|n\s?[°º.]|no\b|tomo|libro|c[oó]mic)\s*(\d+)\)?|\s*#\s*(\d+)/i;
const EDITION =
	/\(?\b(\d+\s?(?:ra|da|ta|er|°|º)\.?\s?ed(?:ici[oó]n)?\b\.?(?: limitada)?|edici[oó]n (?:absoluta|deluxe|limitada|especial|integral))\)?/gi;
const VARIANT =
	/\(?\b(variante\s*\d*(?:\s*\([^)]*\))?|(?:tapa|portada|cubierta)?\s*alternativa[^)]*)\)?/i;

function parseTitle(title, isPanini) {
	const editions = [...title.matchAll(EDITION)].map((m) => squash(m[1]));
	const variant = title.match(VARIANT)?.[1].trim() || null;
	const total = title.match(/\(de (\d+)\)/i)?.[1] ?? null;
	const bare = squash(
		title
			.replace(EDITION, '')
			.replace(VARIANT, '')
			.replace(/\(de \d+\)/i, '')
			.replace(/\(\s*\)/g, '')
	).replace(/[\s:-]+$/, '');
	// Panini titles often end in a plain number ("KIYOSHI EL EXORCISTA 1").
	const m = bare.match(NUMBER) ?? (isPanini ? bare.match(/\s(\d{1,2})$/) : null);
	const series = m ? bare.slice(0, m.index).replace(/[\s:,-]+$/, '') : null;
	return {
		series: series || null,
		number: m ? String(Number(m[1] ?? m[2])) : null,
		number_kind: m ? (m[0].includes('#') ? 'issue' : 'volume') : null,
		series_total: total ? Number(total) : null,
		edition: editions.join('; ') || null,
		variant
	};
}

function parseAuthors(lines) {
	const line = lines.find((l) => /^autor(?:es|as|a)?\s*:/i.test(l));
	if (!line) return [];
	const text = line.replace(/^[^:]*:/, '').split(/\b(?:formato|isbn)\s*:/i)[0];
	return text
		.split(/\s*[•|;]\s*|\s+[-–/]\s+|,\s+/)
		.map((part) => {
			const role =
				part.match(/^(arte|gui[oó]n|dibujo|color|historia)\s*:/i)?.[1] ??
				part.match(/\((arte|gui[oó]n|dibujo|color|historia)\)/i)?.[1] ??
				null;
			const name = squash(
				part
					.replace(/^(arte|gui[oó]n|dibujo|color|historia)\s*:/i, '')
					.replace(/\((arte|gui[oó]n|dibujo|color|historia)\)/i, '')
			);
			return { name, role: role?.toLowerCase() ?? null };
		})
		.filter(
			(a) => a.name && a.name.length < 60 && !/^(otros|varios|varios autores)\.?$/i.test(a.name)
		);
}

const BINDINGS = [
	['tapa dura', /tapa dura/i],
	['sobrecubierta', /sobre ?cubierta/i],
	['solapas', /solapas?/i],
	['tapa blanda', /tapa blanda|r[uú]stica|libro blanda/i],
	['revista', /revista|sin lomo/i]
];
function parseFormat(lines) {
	const text = lines.join(' | ');
	const raw = text.match(/(?:formato|encuadernaci[oó]n)\s*:\s*([^|\d]*)/i)?.[1] ?? '';
	const size = text.match(/(\d{1,2}(?:[.,]\d+)?)\s*x\s*(\d{1,2}(?:[.,]\d+)?)\s*cm/i);
	const num = (n) => Number(n.replace(',', '.'));
	return {
		format: squash(raw).replace(/[,.]$/, '') || null,
		binding: BINDINGS.find(([, re]) => re.test(raw))?.[0] ?? null,
		size_cm: size ? [num(size[1]), num(size[2])] : null,
		pages: Number(text.match(/(\d{2,4})\s*p[aá]g/i)?.[1]) || null
	};
}

// The store has no publisher field. Best evidence first; null when nothing points to one.
const PUBLISHER_BY_ISBN = [
	[/^978987(724|819)/, 'Ovni Press'],
	[/^9789504(9|7|6|8)/, 'Planeta'],
	[/^978607/, 'Panini'],
	[/^978841[67]/, 'ECC']
];
const PUBLISHER_BY_CATEGORY = [
	[/Moztros/, 'Moztros'],
	[/Planeta/, 'Planeta'],
	[/Kemuri/, 'Kemuri'],
	[/Hotel de las ideas/i, 'Hotel de las Ideas'],
	[/Distrito manga/i, 'Distrito Manga'],
	[/PANINI/i, 'Panini'],
	[/Capitán Ediciones/, 'Capitán Ediciones'],
	[/Ovni Manga|Nacional > Ovni/, 'Ovni Press']
];
function findPublisher(lines, tags, isbn, categories) {
	const stated = lines.find((l) => /^editorial\s*:/i.test(l));
	if (stated) return [squash(stated.split(':')[1]), 'stated'];
	if (tags.includes('ECC')) return ['ECC', 'tag'];
	const byCategory = PUBLISHER_BY_CATEGORY.find(([re]) => re.test(categories.join(' > ')));
	const byIsbn = isbn && PUBLISHER_BY_ISBN.find(([re]) => re.test(isbn));
	if (byIsbn && !/Moztros/.test(byCategory?.[1])) return [byIsbn[1], 'isbn_prefix'];
	if (byCategory) return [byCategory[1], 'category'];
	return [null, null];
}

function parse(rec) {
	const title = squash(decode(rec.crumbs.at(-1)));
	const categories = rec.crumbs.slice(1, -1).map(squash);
	const lines = toLines(rec.description);
	const variant = rec.variants[0] ?? {};
	const isbnText = lines.join(' ').match(/isbn\s*:?\s*([\d\-– .]{9,25}[\dx])/i)?.[1] ?? '';
	const isbnDigits = isbnText.replace(/\D/g, '');
	const sku = variant.sku?.trim() || null;
	const skuRounded = /0{6}$/.test(sku ?? '');
	const isbn = isIsbn(isbnDigits) ? isbnDigits : !skuRounded && isIsbn(sku ?? '') ? sku : null;
	const tags = rec.tags ? JSON.parse(`[${rec.tags.replace(/'/g, '"')}]`) : [];
	const [publisher, publisher_source] = findPublisher(lines, tags, isbn, categories);
	const collects = lines.find(
		(l) =>
			/^(corresponde a|recopila|contiene|contenido)\b/i.test(l) &&
			/#\s?\d/.test(l) &&
			l.length < 220
	);
	return {
		title,
		...parseTitle(title, /PANINI/i.test(categories.join())),
		publisher,
		publisher_source,
		categories,
		tags,
		genre:
			lines
				.find((l) => /^g[eé]nero\s*:/i.test(l))
				?.split(':')[1]
				.trim() ?? null,
		authors: parseAuthors(lines),
		...parseFormat(lines),
		collects:
			collects?.replace(/^(corresponde a|recopila|contiene|contenido)\s*:?\s*/i, '') ?? null,
		isbn,
		sku: skuRounded ? null : sku,
		sku_rounded: skuRounded,
		price_cents: variant.price_number_raw ?? null,
		list_price_cents: variant.compare_at_price_number_raw ?? null,
		in_stock: Boolean(variant.available),
		url: rec.url,
		fetched_at: rec.fetched_at
	};
}

const products = readRaw()
	.map(parse)
	.sort((a, b) => a.url.localeCompare(b.url));
fs.mkdirSync(path.dirname(args.out), { recursive: true });
fs.writeFileSync(args.out, JSON.stringify(products, null, '\t') + '\n');
console.log(`${products.length} products written to ${args.out}`);
