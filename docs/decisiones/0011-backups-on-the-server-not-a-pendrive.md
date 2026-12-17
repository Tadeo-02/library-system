# 0011 Backups on the server, not on a pendrive

Status: accepted (owner, 2026-12-17). Changes the backups point of 0009.

**Context.** The plan had the shop copy each backup to a pendrive and take it out of the shop once a week, so a
theft or a fire would not lose the data. The owner doubts the shop will keep that routine.

**Decision.**

- The wiki and the shop's guides no longer ask for a pendrive. The copy off the shop is the online server and its
  own backups (0009).
- Each PC keeps making its backups as today: on opening and every 2 hours if something changed. They stay on the
  PC. If the server and its copies are lost, a new one starts from the newest full copy of a PC, as 0009 says.
- The app's "second folder" in Copias stays in the code. It is no longer part of the shop's routine.

**Why.** A routine nobody follows protects nothing. The server copies the data out of the shop with no one
having to remember it.

**Options left out.** Keeping the weekly pendrive routine: the owner expects it not to be used.

**Consequences.**

- Until online mode is turned on, every copy is on the shop's PC. A theft, a fire or a broken disk loses the
  data, except spreadsheets exported and kept somewhere else. The server, and who hosts it, is still an open
  question.
- If a PC breaks in online mode, a new PC is paired and switched to online: it downloads everything from the
  server.
