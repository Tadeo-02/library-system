# Sample data

The data file is **not in this repo**: git ignores it, so it exists only on computers where someone ran the
script below.

`ovnipress-sample.json` holds facts about 1,001 products from the public Ovnipress store
(https://www.ovnipress.net), collected on 2026-12-13/14.

**For local testing only.** Don't ship it with the app or present it as our own catalog. Prices and stock
are a snapshot and go out of date. It has no product descriptions or images.

## Good to know

- `price_cents` is ARS cents. `list_price_cents` is the price before a discount, when there is one.
- `series`, `number`, `edition` and `variant` are parsed from the title, so expect a few mistakes.
- `publisher` is usually worked out, not stated by the store. `publisher_source` says how: `stated`,
  `tag`, `isbn_prefix` or `category`.
- `isbn` always has a valid check digit, but 9 ISBNs are shared by more than one product.
- `sku_rounded` marks SKUs damaged in the store's own data (`9789880000000`). Their `sku` is `null`.
- `in_stock` was true or false at collection time. Quantities are not included.

## Getting the file

`scripts/fetch-ovnipress-sample.mjs` reads product pages one at a time, about one per second, as the
store's `robots.txt` and `agents.md` allow. A full run takes about 25 minutes. Keep the raw file outside
the repo, because it contains the store's descriptions.

```bash
node scripts/fetch-ovnipress-sample.mjs --raw /tmp/ovni.jsonl --out seed/ovnipress-sample.json
```

## Loading it into the app

Close the app first. This adds the products to the app's own database, with tags, authors and made-up stock
(1 to 10 units for products the store had). Running it again only adds what is missing.

```bash
npm run seed:ovnipress
npm run seed:ovnipress -- --db /tmp/test.db   # another database
```

## Example merch

`npm run seed:merch` adds about 20 made-up merch items (cups, T-shirts in sizes, figures, posters) with a
category, brand and character, to try the Merch section. It takes `--db` too, and running it again skips what
is already there. Close the app first.
