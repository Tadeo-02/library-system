-- Online mode (decision 0009): what each PC keeps for itself. Tables named `local_*` never travel: the
-- server doesn't send them, and a PC doesn't send them.

-- Sales made in online mode wait here until the server confirms them (sales rules 14, 15 and 27).
CREATE TABLE local_outbox (
    id         INTEGER PRIMARY KEY,                          -- the order they are sent in
    request_id TEXT    NOT NULL UNIQUE CHECK (length(request_id) = 36),
    payload    TEXT    NOT NULL,                             -- the sale to send, as JSON (`sales::SentSale`)
    sold_at    TEXT    NOT NULL,                             -- PC clock, UTC
    status     TEXT    NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'sent', 'problem')),
    problem    TEXT,                                         -- why the server couldn't save it
    sale_id    INTEGER,                                      -- the server's sale number, once sent
    sent_at    TEXT                                          -- when the server confirmed it
);
CREATE INDEX local_outbox_status ON local_outbox (status, id);

-- Where this PC's copy of the server is: `epoch` (which server) and `seq` (last change number applied).
CREATE TABLE local_sync (
    key   TEXT PRIMARY KEY,
    value
);
