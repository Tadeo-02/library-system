# 0009 Online database, with sales that work offline

Status: accepted (owner, 2026-12-16). Not built. Replaces 0007 and changes part of 0001. Its backups
point is changed by 0011.

**Context.** The shop has two PCs in the same shop. Both use the same system, and the client wants the data
reached through the internet. The shop pays its own internet. Connection problems are the shop's matter, but the
counter must not stop when the internet drops. The client says their current system is slow with about 14,000
items. Who hosts the database, and what it costs, is not decided yet.

**Decision.**

- One database on a server on the internet is the truth for both PCs. Each PC keeps a full copy in its own
  SQLite file: products, prices, stock and sales. Searching and scanning always use that copy.
- The app has two modes. **Local**, the default: one PC, its own SQLite file, as today. **Online**: the PC works
  with the server. Online mode is built now and turned on later, once the server exists.
- Without a connection, a PC can only sell. Each sale is saved on the PC with a unique id and waits in a queue.
  When the connection comes back, the queue goes to the server in order. The server keeps each sale once.
- Everything else needs the connection: products, prices, stock movements, voiding a sale.
- Backups: the server keeps its own, and each PC keeps the backups it makes today (on the PC, see 0011). If the
  server is lost, a new one starts from the newest full copy of a PC, and then both PCs send their queues.
  (Owner, 2026-12-16.)

**Why.** Reads never wait for the internet, so the counter stays fast. Only sales are written offline, and they
only remove stock, so the two PCs can't make conflicting changes to a product, a price or an internal code.

**Options left out.** A PC as server for the other (0007): one PC off means the other can't sell. Sending every
request to the server: no internet means no sales, and every scan waits for the network. Both PCs editing
everything offline and merging later: conflicts on prices, products and internal codes.

**Consequences.**

- Without a connection, a PC can sell more than its copy shows: the item is in the clerk's hand, and the copy
  can be behind or wrong. The server fixes the count with an automatic adjustment. See sales rule 14 and stock
  rule 10.
- Sales from the other PC, and changes made there, show up only after the next sync.
- A server, and maybe a monthly cost, are needed before online mode can be used.
- The plan: `docs/arquitectura-2-pcs.md`.
