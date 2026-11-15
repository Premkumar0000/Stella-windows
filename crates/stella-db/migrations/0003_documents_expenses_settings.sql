-- Stella migration 0003: more document types, conversions, expenses/other income, settings.

-- Supplier's own bill number (purchases) and the document this one was created from.
ALTER TABLE documents ADD COLUMN ref_number TEXT;
ALTER TABLE documents ADD COLUMN source_doc_id TEXT REFERENCES documents (id);
CREATE INDEX documents_by_source ON documents (source_doc_id) WHERE source_doc_id IS NOT NULL;

-- Expense and income categories are ledger accounts (kind 'expense' / 'income', system_key 'expcat:'/'inccat:').
-- An expense or other-income entry is one record with optional GST.
CREATE TABLE cash_entries (
    id              TEXT PRIMARY KEY,
    business_id     TEXT NOT NULL REFERENCES businesses (id),
    entry_type      TEXT NOT NULL CHECK (entry_type IN ('expense', 'other_income')),
    entry_number    TEXT NOT NULL,
    entry_date      TEXT NOT NULL,
    category_id     TEXT NOT NULL REFERENCES accounts (id),
    party_id        TEXT REFERENCES parties (id),
    party_name      TEXT,
    party_gstin     TEXT,
    description     TEXT,
    taxable         INTEGER NOT NULL CHECK (taxable >= 0),
    gst_rate        INTEGER NOT NULL DEFAULT 0,
    cgst            INTEGER NOT NULL DEFAULT 0,
    sgst            INTEGER NOT NULL DEFAULT 0,
    utgst           INTEGER NOT NULL DEFAULT 0,
    igst            INTEGER NOT NULL DEFAULT 0,
    total           INTEGER NOT NULL CHECK (total > 0),
    mode            TEXT NOT NULL,
    account_id      TEXT NOT NULL REFERENCES accounts (id),
    reference       TEXT,
    status          TEXT NOT NULL DEFAULT 'recorded' CHECK (status IN ('recorded', 'cancelled')),
    created_by      TEXT NOT NULL REFERENCES users (id),
    created_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (business_id, entry_type, entry_number)
) STRICT;

CREATE INDEX cash_entries_by_date ON cash_entries (business_id, entry_type, entry_date);

CREATE TRIGGER cash_entries_guard_update BEFORE UPDATE ON cash_entries
WHEN NOT (OLD.status = 'recorded' AND NEW.status = 'cancelled' AND NEW.total = OLD.total AND NEW.id = OLD.id)
BEGIN SELECT RAISE(ABORT, 'entries cannot be changed; cancel instead'); END;
CREATE TRIGGER cash_entries_no_delete BEFORE DELETE ON cash_entries
BEGIN SELECT RAISE(ABORT, 'entries cannot be deleted; cancel instead'); END;

-- Per-business preferences (invoice terms, printing options). Key/value keeps migrations rare.
CREATE TABLE business_settings (
    business_id  TEXT NOT NULL REFERENCES businesses (id),
    key          TEXT NOT NULL,
    value        TEXT NOT NULL,
    updated_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (business_id, key)
) STRICT, WITHOUT ROWID;

-- Backups created by Stella (for history; the files live where the user chose).
CREATE TABLE backup_history (
    id          TEXT PRIMARY KEY,
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    kind        TEXT NOT NULL CHECK (kind IN ('manual', 'before_restore', 'automatic')),
    file_name   TEXT NOT NULL,
    size_bytes  INTEGER NOT NULL,
    created_by  TEXT REFERENCES users (id)
) STRICT;
