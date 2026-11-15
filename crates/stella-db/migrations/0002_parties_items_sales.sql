-- Stella migration 0002: parties, items, stock ledger, sale invoices and payments.
-- Money: INTEGER paise. Quantity: INTEGER thousandths of a unit. Rates: INTEGER hundredths of a percent.

CREATE TABLE parties (
    id                 TEXT PRIMARY KEY,
    business_id        TEXT NOT NULL REFERENCES businesses (id),
    name               TEXT NOT NULL CHECK (length(trim(name)) > 0),
    party_type         TEXT NOT NULL CHECK (party_type IN ('customer', 'supplier', 'both')),
    gst_treatment      TEXT NOT NULL CHECK (gst_treatment IN ('registered', 'composition', 'unregistered', 'consumer', 'overseas', 'sez')),
    gstin              TEXT CHECK (gstin IS NULL OR length(gstin) = 15),
    state_code         TEXT CHECK (state_code IS NULL OR length(state_code) = 2),
    phone              TEXT,
    email              TEXT,
    billing_address    TEXT,
    shipping_address   TEXT,
    credit_limit       INTEGER CHECK (credit_limit IS NULL OR credit_limit >= 0),
    credit_days        INTEGER CHECK (credit_days IS NULL OR credit_days BETWEEN 0 AND 3650),
    created_by         TEXT NOT NULL REFERENCES users (id),
    created_at         TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at         TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    archived_at        TEXT
) STRICT;

CREATE UNIQUE INDEX parties_name ON parties (business_id, name COLLATE NOCASE) WHERE archived_at IS NULL;
CREATE INDEX parties_phone ON parties (business_id, phone);

CREATE TABLE items (
    id                           TEXT PRIMARY KEY,
    business_id                  TEXT NOT NULL REFERENCES businesses (id),
    name                         TEXT NOT NULL CHECK (length(trim(name)) > 0),
    item_type                    TEXT NOT NULL CHECK (item_type IN ('goods', 'service')),
    code                         TEXT,
    barcode                      TEXT,
    hsn_sac                      TEXT CHECK (hsn_sac IS NULL OR (length(hsn_sac) BETWEEN 4 AND 8)),
    unit_code                    TEXT NOT NULL,
    category                     TEXT,
    sale_price                   INTEGER NOT NULL DEFAULT 0 CHECK (sale_price >= 0),
    sale_price_includes_tax      INTEGER NOT NULL DEFAULT 0 CHECK (sale_price_includes_tax IN (0, 1)),
    purchase_price               INTEGER NOT NULL DEFAULT 0 CHECK (purchase_price >= 0),
    purchase_price_includes_tax  INTEGER NOT NULL DEFAULT 0 CHECK (purchase_price_includes_tax IN (0, 1)),
    mrp                          INTEGER CHECK (mrp IS NULL OR mrp >= 0),
    gst_rate                     INTEGER NOT NULL DEFAULT 0 CHECK (gst_rate BETWEEN 0 AND 10000),
    cess_rate                    INTEGER NOT NULL DEFAULT 0 CHECK (cess_rate BETWEEN 0 AND 10000),
    track_stock                  INTEGER NOT NULL DEFAULT 1 CHECK (track_stock IN (0, 1)),
    low_stock_qty                INTEGER CHECK (low_stock_qty IS NULL OR low_stock_qty >= 0),
    description                  TEXT,
    created_by                   TEXT NOT NULL REFERENCES users (id),
    created_at                   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at                   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    archived_at                  TEXT,
    CHECK (item_type = 'goods' OR track_stock = 0)
) STRICT;

CREATE UNIQUE INDEX items_name ON items (business_id, name COLLATE NOCASE) WHERE archived_at IS NULL;
CREATE UNIQUE INDEX items_code ON items (business_id, code) WHERE code IS NOT NULL AND archived_at IS NULL;
CREATE INDEX items_barcode ON items (business_id, barcode) WHERE barcode IS NOT NULL;

-- Stock is never a stored number: on-hand = SUM(qty) of movements.
CREATE TABLE stock_movements (
    id             TEXT PRIMARY KEY,
    business_id    TEXT NOT NULL REFERENCES businesses (id),
    item_id        TEXT NOT NULL REFERENCES items (id),
    movement_date  TEXT NOT NULL,
    qty            INTEGER NOT NULL CHECK (qty <> 0),
    unit_cost      INTEGER CHECK (unit_cost IS NULL OR unit_cost >= 0),
    source_type    TEXT NOT NULL,      -- 'opening', 'sale', 'sale_cancel', 'adjustment', 'purchase', ...
    source_id      TEXT,
    note           TEXT,
    created_by     TEXT NOT NULL REFERENCES users (id),
    created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE INDEX stock_movements_item ON stock_movements (business_id, item_id, movement_date);

CREATE TRIGGER stock_movements_no_update BEFORE UPDATE ON stock_movements
BEGIN SELECT RAISE(ABORT, 'stock movements are immutable; post a reversal'); END;
CREATE TRIGGER stock_movements_no_delete BEFORE DELETE ON stock_movements
BEGIN SELECT RAISE(ABORT, 'stock movements are immutable; post a reversal'); END;

-- Numbering series: per business, document type and financial year.
CREATE TABLE document_series (
    business_id   TEXT NOT NULL REFERENCES businesses (id),
    doc_type      TEXT NOT NULL,
    fy_label      TEXT NOT NULL,
    prefix        TEXT NOT NULL DEFAULT '',
    next_number   INTEGER NOT NULL DEFAULT 1 CHECK (next_number > 0),
    PRIMARY KEY (business_id, doc_type, fy_label)
) STRICT, WITHOUT ROWID;

-- Issued documents keep a frozen copy of party and item details as they were when issued.
CREATE TABLE documents (
    id                 TEXT PRIMARY KEY,
    business_id        TEXT NOT NULL REFERENCES businesses (id),
    doc_type           TEXT NOT NULL,
    doc_number         TEXT NOT NULL,
    doc_date           TEXT NOT NULL,
    due_date           TEXT,
    party_id           TEXT REFERENCES parties (id),
    party_name         TEXT NOT NULL,
    party_gstin        TEXT,
    party_phone        TEXT,
    billing_address    TEXT,
    place_of_supply    TEXT NOT NULL,
    supply_type        TEXT NOT NULL CHECK (supply_type IN ('intra', 'intra_ut', 'inter')),
    gross              INTEGER NOT NULL,
    discount           INTEGER NOT NULL,
    taxable            INTEGER NOT NULL,
    cgst               INTEGER NOT NULL,
    sgst               INTEGER NOT NULL,
    utgst              INTEGER NOT NULL,
    igst               INTEGER NOT NULL,
    cess               INTEGER NOT NULL,
    round_off          INTEGER NOT NULL,
    grand_total        INTEGER NOT NULL CHECK (grand_total >= 0),
    notes              TEXT,
    status             TEXT NOT NULL DEFAULT 'issued' CHECK (status IN ('issued', 'cancelled')),
    cancel_reason      TEXT,
    cancelled_by       TEXT REFERENCES users (id),
    cancelled_at       TEXT,
    created_by         TEXT NOT NULL REFERENCES users (id),
    created_at         TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (business_id, doc_type, doc_number)
) STRICT;

CREATE INDEX documents_by_date ON documents (business_id, doc_type, doc_date);
CREATE INDEX documents_by_party ON documents (business_id, party_id, doc_date);

-- Only the cancellation fields may change, and only from 'issued' to 'cancelled'.
CREATE TRIGGER documents_guard_update BEFORE UPDATE ON documents
WHEN NOT (
    OLD.status = 'issued' AND NEW.status = 'cancelled'
    AND NEW.id = OLD.id AND NEW.business_id = OLD.business_id AND NEW.doc_type = OLD.doc_type
    AND NEW.doc_number = OLD.doc_number AND NEW.doc_date = OLD.doc_date
    AND NEW.party_id IS OLD.party_id AND NEW.party_name = OLD.party_name
    AND NEW.grand_total = OLD.grand_total AND NEW.taxable = OLD.taxable
    AND NEW.cgst = OLD.cgst AND NEW.sgst = OLD.sgst AND NEW.utgst = OLD.utgst
    AND NEW.igst = OLD.igst AND NEW.cess = OLD.cess AND NEW.round_off = OLD.round_off
)
BEGIN SELECT RAISE(ABORT, 'issued documents cannot be changed; cancel and re-issue'); END;
CREATE TRIGGER documents_no_delete BEFORE DELETE ON documents
BEGIN SELECT RAISE(ABORT, 'documents cannot be deleted; cancel instead'); END;

CREATE TABLE document_lines (
    id                  TEXT PRIMARY KEY,
    document_id         TEXT NOT NULL REFERENCES documents (id),
    line_no             INTEGER NOT NULL,
    item_id             TEXT REFERENCES items (id),
    item_name           TEXT NOT NULL,
    hsn_sac             TEXT,
    unit_code           TEXT NOT NULL,
    qty                 INTEGER NOT NULL CHECK (qty > 0),
    unit_price          INTEGER NOT NULL CHECK (unit_price >= 0),
    price_includes_tax  INTEGER NOT NULL CHECK (price_includes_tax IN (0, 1)),
    discount_percent    INTEGER NOT NULL DEFAULT 0,
    discount_amount     INTEGER NOT NULL,
    gst_rate            INTEGER NOT NULL,
    cess_rate           INTEGER NOT NULL,
    taxable             INTEGER NOT NULL,
    cgst                INTEGER NOT NULL,
    sgst                INTEGER NOT NULL,
    utgst               INTEGER NOT NULL,
    igst                INTEGER NOT NULL,
    cess                INTEGER NOT NULL,
    total               INTEGER NOT NULL,
    UNIQUE (document_id, line_no)
) STRICT;

CREATE TRIGGER document_lines_no_update BEFORE UPDATE ON document_lines
BEGIN SELECT RAISE(ABORT, 'document lines are immutable'); END;
CREATE TRIGGER document_lines_no_delete BEFORE DELETE ON document_lines
BEGIN SELECT RAISE(ABORT, 'document lines are immutable'); END;

-- Bank and e-wallet accounts. Details are for printing on invoices and for the user's records only;
-- Stella never stores banking passwords, UPI PINs, OTPs or card numbers.
CREATE TABLE bank_accounts (
    account_id      TEXT PRIMARY KEY REFERENCES accounts (id),
    business_id     TEXT NOT NULL REFERENCES businesses (id),
    display_name    TEXT NOT NULL CHECK (length(trim(display_name)) > 0),
    bank_name       TEXT,
    account_number  TEXT,
    ifsc            TEXT CHECK (ifsc IS NULL OR length(ifsc) = 11),
    holder_name     TEXT,
    upi_id          TEXT,
    print_on_invoice INTEGER NOT NULL DEFAULT 0 CHECK (print_on_invoice IN (0, 1)),
    created_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE TABLE payments (
    id            TEXT PRIMARY KEY,
    business_id   TEXT NOT NULL REFERENCES businesses (id),
    direction     TEXT NOT NULL CHECK (direction IN ('in', 'out')),
    receipt_number TEXT NOT NULL,
    party_id      TEXT REFERENCES parties (id),
    party_name    TEXT NOT NULL,
    payment_date  TEXT NOT NULL,
    amount        INTEGER NOT NULL CHECK (amount > 0),
    mode          TEXT NOT NULL CHECK (mode IN ('cash', 'upi', 'bank_transfer', 'cheque', 'card', 'other')),
    account_id    TEXT NOT NULL REFERENCES accounts (id),
    reference     TEXT,               -- UPI reference / cheque number; never a PIN or password
    notes         TEXT,
    created_by    TEXT NOT NULL REFERENCES users (id),
    created_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (business_id, direction, receipt_number)
) STRICT;

CREATE INDEX payments_by_party ON payments (business_id, party_id, payment_date);
CREATE INDEX payments_by_date ON payments (business_id, payment_date);

CREATE TRIGGER payments_no_update BEFORE UPDATE ON payments
BEGIN SELECT RAISE(ABORT, 'payments are immutable'); END;
CREATE TRIGGER payments_no_delete BEFORE DELETE ON payments
BEGIN SELECT RAISE(ABORT, 'payments are immutable'); END;

CREATE TABLE payment_allocations (
    payment_id   TEXT NOT NULL REFERENCES payments (id),
    document_id  TEXT NOT NULL REFERENCES documents (id),
    amount       INTEGER NOT NULL CHECK (amount > 0),
    PRIMARY KEY (payment_id, document_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX payment_allocations_doc ON payment_allocations (document_id);
