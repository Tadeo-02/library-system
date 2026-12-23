# Reports

## Sales by month (built)

(Owner, 2026-12-23, all six rules.) Reads nothing new: the same sales and returns as the screen Ventas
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

## Not built yet

HU-20 also asks for the best-selling products and a free date range. Profit has no rules yet. Propose the rules to the
owner first.
