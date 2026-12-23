# Reports

## Sales by month (built)

(Owner, 2026-12-23, all six rules.) It reads the same sales and returns as the screen Ventas
([sales.md](sales.md)).

1. The clerk picks a year and sees one row per month: sales, returns, web (already paid) and total. The year's total
   goes below.
2. A month's total is the sum of the "Total del día" of its days ([sales.md](sales.md) rules 8, 12, 17, 25 and 33):
   - A return comes off the month it was made, not the month of its sale.
   - A voided sale leaves its own month.
   - A fair sale counts on the day of the fair.
   - An exchange counts on the day of the exchange.
3. A past month can change: voiding a November sale today, or loading an old fair, changes November. There is no
   month closing, just as there is no cash register closing.
4. The number of sales counts the ones that aren't voided, as in Ventas. An exchange adds one sale.
5. The report only reads. In online mode it uses the PC's copy, plus the sales waiting in the queue.
6. The current month is marked "en curso".

Built on the screen Reportes (`F8`): `sales_by_month` in `src-tauri/db/src/reports.rs`. A plain table with no charts,
so it stays fast on a low-end PC.

## Best sellers (built)

(Owner, 2026-12-23, rules 7 to 15.)

7. The 50 products with the most units sold in a period: place, product, units, money and stock now. The stock helps
   decide what to order again.
8. The period is a month or the whole year, picked in the table of sales by month.
9. The order is by units. On a tie, the one that brought in more money goes first.
10. Returns and voided sales work as in rule 2:
    - A return takes off its units and money in the month it was made, also when the product came back damaged.
    - A voided sale leaves its own month. What had been returned before already came off its own month.
    - A product left with 0 units or less doesn't show.
11. The money is what was really charged: less the line's discount and its share of the sale's discount
    ([sales.md](sales.md) rules 9 and 22). So all the products together, shown or not, add up to the period's total.
12. Each size or variant cover counts apart: it is its own product, with its own stock.
13. Inactive products show too, marked "Desactivado": they were sold.
14. A filter by kind: Todos, Libros, Cómics or Merch. The 50 are counted within the kind picked.
15. In online mode it includes the sales waiting in the queue, as in rule 5.

Built on the screen Reportes, below the months: `best_sellers` in `src-tauri/db/src/reports.rs`.

## Not built yet

HU-20 also asks for a free date range: month and year may be enough (to confirm). Profit has no rules yet. Propose the
rules to the owner first.
