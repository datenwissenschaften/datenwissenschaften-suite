-- Toki data format 1. A newer format raises user_version; older Tokis then refuse the file.
BEGIN;

CREATE TABLE company (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  name TEXT NOT NULL,
  address TEXT NOT NULL,
  logo_path TEXT NOT NULL,
  signature_path TEXT NOT NULL,
  submitted_by TEXT NOT NULL
);

CREATE TABLE customer (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL UNIQUE COLLATE NOCASE,
  short_name TEXT NOT NULL,
  address TEXT NOT NULL,
  report_folder TEXT NOT NULL
);

CREATE TABLE customer_rate (
  owner INTEGER NOT NULL REFERENCES customer (id) ON DELETE CASCADE,
  valid_from TEXT NOT NULL,
  cents_per_hour INTEGER NOT NULL CHECK (cents_per_hour >= 0),
  PRIMARY KEY (owner, valid_from)
);

CREATE TABLE project (
  id INTEGER PRIMARY KEY,
  customer_id INTEGER NOT NULL REFERENCES customer (id),
  name TEXT NOT NULL UNIQUE COLLATE NOCASE,
  purchase_order TEXT NOT NULL,
  budget_quarters INTEGER CHECK (budget_quarters > 0),
  archived INTEGER NOT NULL CHECK (archived IN (0, 1))
);

CREATE TABLE project_rate (
  owner INTEGER NOT NULL REFERENCES project (id) ON DELETE CASCADE,
  valid_from TEXT NOT NULL,
  cents_per_hour INTEGER NOT NULL CHECK (cents_per_hour >= 0),
  PRIMARY KEY (owner, valid_from)
);

-- One row per (date, project, task); hours in quarter hours.
CREATE TABLE entry (
  date TEXT NOT NULL,
  project_id INTEGER NOT NULL REFERENCES project (id),
  task TEXT NOT NULL CHECK (task <> ''),
  quarters INTEGER NOT NULL CHECK (quarters BETWEEN 1 AND 96),
  PRIMARY KEY (date, project_id, task)
);
CREATE INDEX entry_by_project ON entry (project_id, date);

PRAGMA user_version = 1;
COMMIT;
