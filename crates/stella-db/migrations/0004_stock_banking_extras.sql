-- Stella migration 0004: godowns, batches & expiry, invoice discount & charges, cheques, loans, logo.

CREATE TABLE warehouses (
    id           TEXT PRIMARY KEY,
    business_id  TEXT NOT NULL REFERENCES businesses (id),
    name         TEXT NOT NULL CHECK (length(trim(name)) > 0),
    address      TEXT,
    is_default   INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    archived_at  TEXT
) STRICT;
CREATE UNIQUE INDEX warehouses_name ON warehouses (business_id, name COLLATE NOCASE) WHERE archived_at IS NULL;
CREATE UNIQUE INDEX warehouses_default ON warehouses (business_id) WHERE is_default = 1;

CREATE TABLE item_batches (
    id           TEXT PRIMARY KEY,
    business_id  TEXT NOT NULL REFERENCES businesses (id),
    item_id      TEXT NOT NULL REFERENCES items (id),
    batch_no     TEXT NOT NULL CHECK (length(trim(batch_no)) > 0),
    mfg_date     TEXT,
    expiry_date  TEXT,
    created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (item_id, batch_no)
) STRICT;
CREATE INDEX item_batches_expiry ON item_batches (business_id, expiry_date);

-- Existing movements have no godown: they belong to the business's default godown.
ALTER TABLE stock_movements ADD COLUMN warehouse_id TEXT REFERENCES warehouses (id);
ALTER TABLE stock_movements ADD COLUMN batch_id TEXT REFERENCES item_batches (id);
CREATE INDEX stock_movements_wh ON stock_movements (business_id, warehouse_id, item_id);

ALTER TABLE items ADD COLUMN track_batches INTEGER NOT NULL DEFAULT 0 CHECK (track_batches IN (0, 1));

ALTER TABLE documents ADD COLUMN warehouse_id TEXT REFERENCES warehouses (id);
-- Invoice-level discount (already spread across item lines before tax; kept for printing).
ALTER TABLE documents ADD COLUMN extra_discount INTEGER NOT NULL DEFAULT 0;

-- 'item' or 'charge' (freight, packing… additional charges with their own GST).
ALTER TABLE document_lines ADD COLUMN line_kind TEXT NOT NULL DEFAULT 'item' CHECK (line_kind IN ('item', 'charge'));
ALTER TABLE document_lines ADD COLUMN batch_no TEXT;
ALTER TABLE document_lines ADD COLUMN expiry_date TEXT;

-- Cheque life-cycle for payments made or received by cheque.
CREATE TABLE cheque_status (
    payment_id   TEXT PRIMARY KEY REFERENCES payments (id),
    status       TEXT NOT NULL CHECK (status IN ('open', 'cleared', 'bounced')),
    cheque_date  TEXT,
    note         TEXT,
    updated_by   TEXT REFERENCES users (id),
    updated_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE TABLE loans (
    account_id     TEXT PRIMARY KEY REFERENCES accounts (id),
    business_id    TEXT NOT NULL REFERENCES businesses (id),
    lender         TEXT NOT NULL,
    interest_rate  INTEGER NOT NULL DEFAULT 0 CHECK (interest_rate BETWEEN 0 AND 10000),
    start_date     TEXT NOT NULL,
    created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE TABLE business_logos (
    business_id  TEXT PRIMARY KEY REFERENCES businesses (id),
    mime         TEXT NOT NULL CHECK (mime IN ('image/png', 'image/jpeg')),
    data         BLOB NOT NULL,
    updated_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
