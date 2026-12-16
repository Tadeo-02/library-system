# Sales

## Built

1. Only products in the catalog can be sold. There is no "free line" for an item that isn't loaded: it would
   break invoicing. (Owner, 2026-12-16.)
2. A sale needs at least one line, and each line a quantity of 1 or more.
3. A sale can't take more than the stock. The same product twice in the cart counts together. If any line is
   short, nothing is saved.
4. Prices come from the product at the moment of the sale. The sale keeps the title and unit price of each line,
   so later price changes never change old sales.
5. `total = subtotal − discount`. The sale discount is an amount in cents, from 0 up to the subtotal.
6. Each sale is a whole: the sale, its lines and its stock movements (`reason = 'sale'`) are saved in one
   transaction.
7. A sale can be voided on any day, not only today. Voiding sets `status = 'voided'` and gives back exactly the
   stock the sale took (`reason = 'return'`, same `sale_id`). A sale is voided once only. The sale is never
   deleted.
8. The sales day is the calendar day in local time. The shop never stays open past midnight, and there is no
   cash register closing (cierre de caja).

## Not built yet

9. **Discount per line**, besides the discount on the whole sale. A line discount is in cents, from 0 up to that
   line's total. Merch has no cap. Books and comics are capped at 10 % by law, counting both discounts: see
   rule 9 in [prices.md](prices.md). Today's sale discount doesn't check this yet.
10. **Two payment methods in one sale, at most.** The two parts add up to the total exactly: the clerk balances
    them with the digital method (card or transfer). Change, if any, is given only in cash and is not part of
    the split. Today a sale has one `payment_method`. (Owner, 2026-12-16.)
11. There are no surcharges (no extra for card, no cash discount built in).
12. **Returning part of a sale.** A customer can return one or more items of a sale, and the rest of the sale
    stays. Voiding the whole sale (rule 7) is still possible. A return gives back the stock of the returned
    items only (`reason = 'return'`, same `sale_id`), never more than was sold, and never deletes the sale.
    (Owner, 2026-12-16.)
13. Money for a return goes back by the same method the sale was paid with. (Owner, 2026-12-16.) If the sale
    used two methods, all of it goes back by one of them, picked at the time of the return. The app only records
    the method; it doesn't check it against cash in the drawer. (Owner, 2026-12-16.)

Methods today: `cash` Efectivo, `card` Tarjeta, `transfer` Transferencia, `other` Otro.

See [open-questions.md](open-questions.md) for what is still unknown.
