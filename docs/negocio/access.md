# Access

The app locks with one shared password. There are no users or roles: the 3 employees all do everything (owner,
2026-12-14). This page only keeps out people from outside the shop.

## Built

1. The app opens locked. Without the password, no screen and no data can be seen.
2. There is one password per PC, the same for everyone. It lives in a file next to the database, like
   `online.json`, and not in the database: restoring a backup or switching to online mode never changes it. The
   file keeps only hashes, never the password or the recovery code. The hash is argon2. (Owner, 2026-12-17.)
3. The first time the app opens, it asks for a new password, typed twice. It must have at least 6 characters.
   (Owner, 2026-12-17.)
4. The app locks when it is closed, and with a "Cerrar sesión" button. On screen it is always "Cerrar sesión",
   never "Bloquear", which could confuse the clerks. It never locks by itself after some minutes without use.
   (Owner, 2026-12-17.)
5. While the app is locked, the queue of offline sales keeps sending. Locking never stops sync or loses a sale in
   progress: when the app is unlocked, the cart is still there. (Owner, 2026-12-17.)
6. After 5 wrong passwords in a row, the app waits 30 seconds before the next try. The same goes for the
   recovery code. (Owner, 2026-12-17.)
7. Changing the password needs the current one. (Owner, 2026-12-17.)
8. **Forgotten password.** When the password is first set, the app shows a recovery code once, to write down on
   paper. The code lets someone set a new password. The data is never touched. Once used, the code stops working
   and the app shows a new one. (Owner, 2026-12-17.)
9. If `access.json` is damaged, the app stays locked and says to ask whoever maintains the app. That person
   deletes the file, and the app asks for a new password as the first time. The data is never touched.
   (Owner, 2026-12-17.)
