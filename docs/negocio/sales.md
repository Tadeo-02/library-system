# Sales

## Built

1. Only products in the catalog can be sold. There is no "free line" for an item that isn't loaded: it would
   break invoicing. (Owner, 2026-12-16.)
2. A sale needs at least one line, and each line a quantity of 1 or more.
3. A sale can't take more than the stock. The same product twice in the cart counts together. If any line is
   short, nothing is saved. In online mode, see rules 14 and 16.
4. Prices come from the product as it was when the sale really happened. At the counter, that is the moment of
   the sale. The sale keeps the title and unit price of each line, so later price changes never change old
   sales. A sale made offline uses the PC's copy (rule 16), a sale loaded late uses that day's price (rule
   20), and a preorder picked up uses the price of the day it was paid on the website (rule 24).
   (Owner, 2026-12-16.)
5. `total = subtotal − discount`. The subtotal is the sum of the line totals, each one already less its own
   discount (rule 9). The sale discount is an amount in cents, from 0 up to the subtotal. (Owner, 2026-12-17.)
6. Each sale is a whole: the sale, its lines and its stock movements (`reason = 'sale'`) are saved in one
   transaction. The screen gives each sale a unique id (`request_id`). A sale sent again with the same id is
   not saved twice: the app returns the sale already saved, as it is now, voided or not (plan of decision 0009).
7. A sale can be voided on any day, not only today. Voiding sets `status = 'voided'` and gives back exactly the
   stock the sale took (`reason = 'return'`, same `sale_id`). A sale is voided once only. The sale is never
   deleted. After a partial return, see rule 12.
8. The sales day is the calendar day in local time. The shop never stays open past midnight, and there is no
   cash register closing (cierre de caja).
9. **Discount per line**, besides the discount on the whole sale. A line discount is in cents, for the whole line
   and not per unit, from 0 up to quantity × unit price. Merch has no cap. Books and comics are capped at 10 % by
   law, counting both discounts: see rule 9 in [prices.md](prices.md). It is `sale_items.discount_cents`;
   `line_total_cents` is already less it.
10. **Two payment methods in one sale, at most.** They are two different methods, each pays a part, and the two parts
    add up to the total exactly: the clerk types the digital part (card or transfer) and the app works out the
    rest. Change, if any, is given only in cash and is not part of the split. (Owner, 2026-12-16.) Any two methods
    can be mixed. (Owner, 2026-12-17.) The second method
    and its amount are `sales.second_payment_method` and `second_payment_cents`; `payment_method` paid the rest. On
    the screen Vender it is the button "Dividir pago".
11. There are no surcharges (no extra for card, no cash discount built in).
12. **Returning part of a sale.** A customer can return one or more items of a sale, and the rest of the sale
    stays. Voiding the whole sale (rule 7) is still possible. A return gives back the stock of the returned
    items only (`reason = 'return'`, same `sale_id`), never more than was sold, and never deletes the sale.
    (Owner, 2026-12-16.) After a partial return, voiding the sale gives back only what is still out: the stock
    and the money not returned yet. (Owner, 2026-12-16.)
    - The money of a return comes off the day the return was made, not the day of the sale. The screen Ventas
      shows it as "Devoluciones". Voiding still takes the sale off its own day, less what was returned before:
      that part already came off on its day. (Owner, 2026-12-17.)
    - A sale with everything returned shows "Devuelta" and can't be voided or returned again. (Owner,
      2026-12-17.)
    - Each return is a row in `sale_returns`, with its lines in `sale_return_items`. The sale and its lines don't
      change.
13. Money for a return goes back by the same method the sale was paid with. (Owner, 2026-12-16.) If the sale
    used two methods, all of it goes back by one of them, picked at the time of the return. The app only records
    the method; it doesn't check it against cash in the drawer. (Owner, 2026-12-16.)

Methods today: `cash` Efectivo, `card` Tarjeta, `transfer` Transferencia, and `web` "Web (ya pagado)", only for
preorders paid on the website (rule 25). `other` Otro stays only on old sales (rule 28).

## Online mode (built; on once there is a server: PR 5)

Decision: [0009](../decisiones/0009-online-database-offline-sales.md).

14. A PC checks stock (rule 3) and takes prices (rule 4) from its own copy, less the sales still waiting in its
    queue. Without a connection, a sale may take more than the copy shows: the copy can be behind or wrong, and
    the item is in the clerk's hand. Stock rule 10 fixes the count when the sale reaches the server. Products
    not in the catalog still can't be sold (rule 1). The PC warns "El sistema dice que no hay stock. ¿Vender
    igual?" and the clerk confirms. (Owner, 2026-12-16.)
15. Without a connection, the PC can only sell. Voiding (rule 7), returns (rule 12) and every change to products,
    prices or stock need the connection. The screen says so and asks to try again when it is back. Before any
    other change, the PC sends its queue, so a sale always reaches the server before it can be voided or
    returned. (Owner, 2026-12-16.)
16. The server never refuses a sale made offline: it already happened. Missing stock follows stock rule 10. Its
    prices are the ones the PC had when the sale was made (rule 4).

## Sales made away from the shop (built)

Fairs happen without the system. The shop writes the sales down on a sheet and loads them days later, back at the
shop. (Owner, 2026-12-16.) No PC goes to the fair. In online mode, loading a fair sale needs the connection, like
any change other than a counter sale: it never goes into the queue. (Owner, 2026-12-17.)

17. A sale can be loaded with an earlier date: the day it was really made. It counts on that day. Fair sales are
    normal sales and are not shown apart. (Owner, 2026-12-16.)
18. Loading with an earlier date is only for this case: fair sales, and the purchases of items sold there
    (stock rule 12). Nothing beyond. (Owner, 2026-12-16.) The payment day of rule 24 is not a sale date: it
    only picks the price.
19. The sale also keeps when it was loaded. The sales lists show "Cargada el …" next to it, so a day's total
    that changed later can be explained. (Owner, 2026-12-16.) It shows only when the sale was loaded on a later
    day than the one it counts on. (Owner, 2026-12-17.)
20. Each line takes the price the product had when the sale was made (rule 4): a fair is like a PC without a
    connection. The app gets it from the price history for that day. A product created after that day takes its
    first price. Discounts work as usual, with the book cap of [prices.md](prices.md) rule 9. (Owner,
    2026-12-16.) If the price changed during that day, the sale takes the price at the start of the day, before
    any change of that day: prices are usually changed after hours. (Owner, 2026-12-17.)
21. (Owner, 2026-12-16.)
    - The date can't be in the future.
    - The sale's stock movements carry the sale's date too. Other movements and price changes never take an
      earlier date, except the purchases of rule 18.
    - Stock is checked when the sale is loaded. If it is short, the copies were sold anyway: the app first adds
      an `auto_adjustment` for the missing quantity, with the note `Venta cargada tarde: faltaba stock`, then
      saves the sale. This works in Local mode too, not only online (stock rule 10 is for online mode).

Built on the screen Vender, option "Venta de feria". `sales.sold_at` is when the sale counts (noon of the fair's
day, never later than when it was loaded) and `created_at` is when it was loaded. The screen sends when the day
started here in UTC, because the server's clock may be in another time zone.

## Discount on the whole sale (built)

22. The sale discount is spread over the lines by the same percentage: each line's share is
    `discount × line total ÷ subtotal`. The line total is what is left after the line's own discount (rule 9), so
    no line goes below 0. (Owner, 2026-12-17.) A return gives back the line's price less its share (rule 12), and the
    shares of book lines count against the book cap ([prices.md](prices.md) rule 9). (Owner, 2026-12-16.)
23. Each share is rounded down to the cent, and the cents left over go one by one to the largest lines that have room
    for them, so the shares add up to the discount exactly. A book or comic has room up to its 10 % cap
    ([prices.md](prices.md) rule 9). If no line has room, a discount typed in % leaves those cents out: Vender shows
    and charges the total without them. (Owner, 2026-12-23.) The shares are saved with the sale. Returning part of a
    line gives back its share per unit, worked out the same way. (Owner, 2026-12-16.)

## Preorders picked up (built)

Decision: [0010](../decisiones/0010-preorders-sold-on-the-website.md).

24. A preorder paid on the website is sold in the app when the customer picks it up. Each line takes the price
    of the day the customer paid on the website: the clerk enters that day, and the app gets the price from the
    price history, as in rule 20, with the same discounts and book cap. (Owner, 2026-12-16.)
25. (Owner, 2026-12-16.)
    - The sale uses a new payment method, `web` ("Web (ya pagado)"), and never a second method (rule 10).
    - It counts on the pickup day, but its money is not money in the drawer: day totals show `web` apart.
    - Voiding it or returning part of it gives the stock back as usual. The money goes back through the
      website, not the drawer: by rule 13 the same method is `web`, and the app only records it.
    - The screen Ventas keeps every sale in "Total del día", `web` ones too, and shows the `web` part apart in
      its own box, "Web (ya pagado)". (Owner, 2026-12-18.)
    - It is a counter sale: stock is checked as in rule 3. In online mode it works without a connection and goes
      into the queue like any sale (rule 14); the PC takes the price of the payment day from its own copy.
      (Owner, 2026-12-18.)
    - The payment day can't be in the future.

Built on the screen Vender, option "Retiro de preventa (pagada en la web)". `NewSale.paid_day_start` is when the
payment day started here in UTC; it goes only with `web`, and the app refuses one without the other. The mode goes
off after each sale. `sales` and `sale_returns` accept `web` from migration 0014.

## Offline sales reaching the server (built; on once there is a server: PR 5)

Decision: [0009](../decisiones/0009-online-database-offline-sales.md).

26. A sale made offline counts on the day it was made, not the day it reaches the server: the server keeps the
    PC's time of the sale, and also when it arrived, as for fair sales (rules 17 and 19). (Owner, 2026-12-16.)
    The PC sends its clock's time with each sale, and the server moves the sale by the difference with its own
    clock, so a PC clock that is ahead or behind doesn't change the day. Under a minute is the trip over the
    network and is ignored. A sale never ends up later than when the PC sent it (its clock was moved back in
    between), nor later than the moment it arrives. (Owner, 2026-12-16.)
27. The PC checks each sale before it puts it in its queue, with the same checks the server uses (`check_sent`
    in `sales.rs`): quantities, prices, discount, time and id. A problem shows at the counter, where the clerk
    can fix it. The server can then only refuse a sale for what the PC can't know, such as a product the server
    doesn't have (a server rebuilt from an older copy). It answers "venta con problema" and saves nothing. The
    PC keeps that sale in a list "Ventas con problema", shows it in the top notice and keeps sending the rest of
    its queue. Someone fixes it by hand and sends it again. It is never deleted. (Owner, 2026-12-16.) Until it
    reaches the server, it still counts against the stock the PC shows, like any sale in the queue (rule 14):
    the item left the shop.

## Payment method "Otro" (built)

**Assumption**, to confirm with the shop: they take only cash, card and transfer. (Owner, 2026-12-23.)

28. A new sale can't be paid with `other` ("Otro"): it doesn't say how the sale was paid. Sales that have it keep it,
    and their money goes back by it (rule 13). A sale already waiting in a PC's queue with it still goes through:
    it happened (rule 16).

## Returning something damaged (built)

**Assumption**, to confirm with the shop: they give the money back and count the item as a loss. (Owner, 2026-12-23.)

29. In a return (rule 12), each product can be marked "Está dañado". The money goes back as usual, but the units can't
    be sold again: they come back to stock and leave it at once as a `loss`, in the same transaction, with the note
    `Devuelto dañado, venta #N`. If it was a mistake, that loss is undone from Historial like one typed by hand
    ([stock.md](stock.md) rule 5): the units go back to stock and the money returned doesn't change. If only some
    units of a product are damaged, they are returned apart.

## Typing a discount (built)

**Assumption**, to confirm with the shop: they mostly think of discounts as a percentage. (Owner, 2026-12-23.)

30. Each discount box, the line's (rule 9) and the sale's (rule 5), has a `%` / `$` switch. It starts in `%` for every
    product and every sale. A percentage goes from 0 to 100 and is of the full line, or of the subtotal for the
    sale's. The screen turns it into cents, rounded down, and that amount is what is saved: the sale doesn't keep
    the percentage. If the quantity changes, so does the amount. The 10 % cap on books doesn't change
    ([prices.md](prices.md) rule 9): more than that is refused.

## Exchanging products (built)

**Assumption**, to confirm with the shop: the customer pays the difference, or gets it back. (Owner, 2026-12-23.)

31. In Ventas, "Cambiar" takes back products of a sale and gives others, as one step: a return (rule 12) and a new
    sale, saved together or not at all. The new sale points at that return (`sales.exchange_return_id`) and shows
    "Cambio de la venta #N". It needs the connection in online mode, like a return (rule 15).
32. What comes back is worth what the customer paid for it, less its discounts (rule 22). What they take goes at
    today's price, without discount.
    - If it costs more, the customer pays the difference by cash, card or transfer. The new sale is paid with the
      method of the old one for the part that came back, and with the other one for the difference (rule 10).
    - If it costs less, the difference goes back by a method of the old sale (rule 13).
33. The day's money counts both: the return comes off as in rule 12, and the new sale adds its total. Both count on the
    day of the exchange, so the day's total changes by the difference.
34. If a price changed since the screen showed the difference (another PC), nothing is saved and the screen shows the
    new one. A sale paid on the website or, even in part, with the old "Otro" isn't exchanged this way: a return and
    then a sale. The new sale can be voided or returned like any other; voiding it doesn't undo the return.

See [open-questions.md](open-questions.md) for what is still unknown.
