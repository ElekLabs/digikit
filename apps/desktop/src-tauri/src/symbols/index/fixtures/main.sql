-- A made-up database with the reader views (tools/firmware/reader_views.py, version 2).
-- No firmware data. The test sets image_sha256.
CREATE TABLE xr_function ("entry" INTEGER, "size" INTEGER, "name" TEXT, "name_source" TEXT, "name_mark" TEXT, "role" TEXT, "text" TEXT, "insns" INTEGER, "cost" INTEGER, "pair_release" TEXT, "pair_entry" INTEGER);
INSERT INTO xr_function VALUES (1073745920, 64, 'Build the audio frame', 'declared', NULL, NULL, NULL, 20, NULL, NULL, NULL);
INSERT INTO xr_function VALUES (1073750016, 64, 'Filter page', 'symbol', NULL, NULL, NULL, 20, NULL, NULL, NULL);
CREATE VIEW x_function AS SELECT "entry", "size", "name", "name_source", "name_mark", "role", "text", "insns", "cost", "pair_release", "pair_entry" FROM xr_function;
CREATE TABLE xr_edge ("from_entry" INTEGER, "to_entry" INTEGER, "to_addr" INTEGER, "kind" TEXT, "site" INTEGER);
INSERT INTO xr_edge VALUES (1073750016, 1073745920, 1073745920, 'call', 1073750020);
CREATE VIEW x_edge AS SELECT "from_entry", "to_entry", "to_addr", "kind", "site" FROM xr_edge;
CREATE TABLE xr_parameter ("id" TEXT, "page" TEXT, "name" TEXT, "short" TEXT, "scope" TEXT, "alias" TEXT);
INSERT INTO xr_parameter VALUES ('Filter/Frequency@36', 'Filter', 'Frequency', 'FREQ', 'track', 'cutoff');
INSERT INTO xr_parameter VALUES ('Filter/Q@38', 'Filter', 'Q', 'Q', 'track', 'resonance');
INSERT INTO xr_parameter VALUES ('Amp/Decay Time@52', 'Amp', 'Decay Time', 'DEC', 'track', NULL);
CREATE VIEW x_parameter AS SELECT "id", "page", "name", "short", "scope", "alias" FROM xr_parameter;
CREATE TABLE xr_reads ("entry" INTEGER, "parameter_id" TEXT, "how" TEXT);
CREATE VIEW x_reads AS SELECT "entry", "parameter_id", "how" FROM xr_reads;
CREATE TABLE xr_responds ("entry" INTEGER, "parameter_id" TEXT, "how" TEXT, "first_ms" REAL, "case_id" TEXT);
CREATE VIEW x_responds AS SELECT "entry", "parameter_id", "how", "first_ms", "case_id" FROM xr_responds;
CREATE TABLE xr_evidence ("entry" INTEGER, "kind" TEXT, "text" TEXT, "ref" TEXT);
CREATE VIEW x_evidence AS SELECT "entry", "kind", "text", "ref" FROM xr_evidence;
CREATE TABLE xr_string ("address" INTEGER, "entry" INTEGER, "text" TEXT);
CREATE VIEW x_string AS SELECT "address", "entry", "text" FROM xr_string;
CREATE TABLE xr_meta ("key" TEXT, "value" TEXT);
INSERT INTO xr_meta VALUES ('build_date', '2026-01-02T03:04:05Z');
INSERT INTO xr_meta VALUES ('core', 'main');
INSERT INTO xr_meta VALUES ('cpu', 'coldfire');
INSERT INTO xr_meta VALUES ('image_sha256', '');
INSERT INTO xr_meta VALUES ('missing:x_edge.unresolved', 'a call through a register that Ghidra did not resolve has no row');
INSERT INTO xr_meta VALUES ('missing:x_evidence', 'none found in this database');
INSERT INTO xr_meta VALUES ('missing:x_function.cost', 'no static estimate for ColdFire code');
INSERT INTO xr_meta VALUES ('missing:x_reads', 'no ColdFire analysis records who reads a parameter');
INSERT INTO xr_meta VALUES ('missing:x_responds', 'none found in this database');
INSERT INTO xr_meta VALUES ('missing:x_string', 'none found in this database');
INSERT INTO xr_meta VALUES ('release', 'dt2-1.17');
INSERT INTO xr_meta VALUES ('views_version', '2');
CREATE VIEW x_meta AS SELECT "key", "value" FROM xr_meta;
CREATE VIRTUAL TABLE x_search USING fts5(kind UNINDEXED, entry UNINDEXED, id UNINDEXED, title, body, tokenize='trigram');
INSERT INTO x_search VALUES ('function', 1073745920, NULL, 'Build the audio frame', '0x40001000 FUN_40001000');
INSERT INTO x_search VALUES ('function', 1073750016, NULL, 'Filter page', '0x40002000 FUN_40002000');
INSERT INTO x_search VALUES ('parameter', NULL, 'Filter/Frequency@36', 'Filter Frequency', 'FREQ
cutoff
track');
INSERT INTO x_search VALUES ('parameter', NULL, 'Filter/Q@38', 'Filter Q', 'Q
resonance
track');
INSERT INTO x_search VALUES ('parameter', NULL, 'Amp/Decay Time@52', 'Amp Decay Time', 'DEC
track');
