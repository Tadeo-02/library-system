# Open questions

Don't decide these alone. Ask the owner, then move the answer into the right page.

## Still in docs/preguntas-local.md

Questions 4–17 (Windows version, invoicing, merch). That file stays until they are answered.

## New

- **How the shop gives discounts** (sales rules 5 and 9). Today both discount boxes take pesos, and "20" typed for
  20 % takes $20 off without a warning. The owner asks the shop first (2026-12-17). Typing `$` to mean pesos is
  ruled out. To ask:
  1. Do they think of a discount as a percentage, an amount in pesos or the final price?
  2. Always the same percentages (5, 10, 15) or any?
  3. More often on one product or on the whole sale?
  4. When do they give a discount on a book or comic?
  5. How do they enter it in today's system, and what bothers them about it?

  Ideas, depending on the answer: a `%` box only, a `%` / `$` switch next to the box, or buttons with the usual
  percentages.

- **Is the payment method "Otro" needed?** The owner would remove it (2026-12-17): it doesn't say how the sale was
  paid. To ask the shop: do they take anything besides cash, card and transfer (Mercado Pago with QR, a gift
  voucher, a credit note)? If not, it leaves the screen and stays in the database for old sales. If so, a button
  with that name replaces it.

- **Discontinued** (was catalog rule 15): a mark apart from `active` for a product that can't be ordered again
  but still sells while it has stock. On hold (owner, 2026-12-18): the app has no restock list, so the mark would
  have no effect. Take it up again if a restock list is built (e.g. from `min_stock`): a discontinued product
  would stay off that list. Open then: does it block a `purchase`, can it be unmarked, is it hidden at stock 0.

- **A price of $0 in a publisher's list** (prices rules 16 to 22). Today a row with a price of 0 (or a publisher
  marking a title as out of stock with 0) sets the product's price to 0, as prices rule 1 allows, with no mark in
  the preview. To ask the owner: should a 0 go to "Para cargar a mano" instead? (Reviewer, 2026-12-19.)

- **Who hosts the online database, and what it costs per month.** Not talked about with the client yet. Needed
  before online mode is turned on (decision 0009).
- **Invoicing preorders** (decision 0010): the owner thinks the invoice is made when the customer pays on the
  website, which can be weeks before pickup. To confirm with the accountant. If so, the app never invoices a
  `web` sale. If the accountant says it is made at pickup, the app invoices it then, and the 5-day limit below
  doesn't bite.
- **Invoicing, for the accountant** (HU-04). The owner's idea: sales made offline get their invoice when the
  connection returns, and fair sales maybe aren't invoiced. What was found on 2026-12-16, to check with the
  accountant, not legal advice:
  - Every sale to a final consumer must have an electronic invoice, whatever the amount, for monotributo too
    (ARCA, Monotributo > Comprobantes). Not invoicing fair sales needs the accountant's OK.
  - An invoice for goods can carry a date up to 5 calendar days before or after it is requested, within the same
    month (ARCA's WSFEv1 manual for RG 4291). A blog says RG 5866/2026 changed this from 2026-07-01; not checked
    against the official text.
  - Since 2026-08-01 the CAEA (invoicing without a connection, informed later) is only for contingencies, such
    as a connection failure (RG 5782 and 5852/2026, per blogs; not checked against the official text).
