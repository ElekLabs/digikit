-- A made-up database with the reader views (tools/firmware/reader_views.py, version 2).
-- No firmware data. The test sets image_sha256.
CREATE TABLE xr_function ("entry" INTEGER, "size" INTEGER, "name" TEXT, "name_source" TEXT, "name_mark" TEXT, "role" TEXT, "text" TEXT, "insns" INTEGER, "cost" INTEGER, "pair_release" TEXT, "pair_entry" INTEGER);
INSERT INTO xr_function VALUES (4096, 64, 'Voice block', 'declared', NULL, 'voice', NULL, 20, 20, NULL, NULL);
INSERT INTO xr_function VALUES (4352, 64, 'Convert filter cutoff', 'finding', NULL, NULL, 'Turns the knob word into a coefficient', 64, 64, 'dn2-1.12', 8448);
INSERT INTO xr_function VALUES (4608, 64, 'Convert knob value', 'note', NULL, NULL, NULL, 20, 20, NULL, NULL);
INSERT INTO xr_function VALUES (4864, 64, 'envelope or gain', 'rule', NULL, NULL, NULL, 20, NULL, NULL, NULL);
INSERT INTO xr_function VALUES (5120, 64, NULL, NULL, NULL, NULL, NULL, 20, 20, NULL, NULL);
INSERT INTO xr_function VALUES (5376, 64, 'Filter', 'carried', NULL, NULL, NULL, 20, 20, NULL, NULL);
CREATE VIEW x_function AS SELECT "entry", "size", "name", "name_source", "name_mark", "role", "text", "insns", "cost", "pair_release", "pair_entry" FROM xr_function;
CREATE TABLE xr_edge ("from_entry" INTEGER, "to_entry" INTEGER, "to_addr" INTEGER, "kind" TEXT, "site" INTEGER);
INSERT INTO xr_edge VALUES (4096, 4352, 4352, 'call', 4100);
INSERT INTO xr_edge VALUES (4352, 4608, 4608, 'call', 4360);
INSERT INTO xr_edge VALUES (4352, 4608, 4608, 'call', 4364);
INSERT INTO xr_edge VALUES (4352, NULL, NULL, 'indirect_call', 4368);
INSERT INTO xr_edge VALUES (4352, NULL, 39321, 'call', 4372);
INSERT INTO xr_edge VALUES (NULL, 4352, 4352, 'call', 12288);
INSERT INTO xr_edge VALUES (4608, 5376, 5376, 'jump', 4624);
CREATE VIEW x_edge AS SELECT "from_entry", "to_entry", "to_addr", "kind", "site" FROM xr_edge;
CREATE TABLE xr_parameter ("id" TEXT, "page" TEXT, "name" TEXT, "short" TEXT, "scope" TEXT, "alias" TEXT);
INSERT INTO xr_parameter VALUES ('Filter/Frequency@36', 'Filter', 'Frequency', 'FREQ', 'track', 'cutoff');
INSERT INTO xr_parameter VALUES ('Filter/Q@38', 'Filter', 'Q', 'Q', 'track', 'resonance');
INSERT INTO xr_parameter VALUES ('Amp/Decay Time@52', 'Amp', 'Decay Time', 'DEC', 'track', NULL);
CREATE VIEW x_parameter AS SELECT "id", "page", "name", "short", "scope", "alias" FROM xr_parameter;
CREATE TABLE xr_reads ("entry" INTEGER, "parameter_id" TEXT, "how" TEXT);
INSERT INTO xr_reads VALUES (4352, 'Filter/Frequency@36', 'direct load of its frame word');
INSERT INTO xr_reads VALUES (4096, 'Amp/Decay Time@52', 'direct load of its frame word');
CREATE VIEW x_reads AS SELECT "entry", "parameter_id", "how" FROM xr_reads;
CREATE TABLE xr_responds ("entry" INTEGER, "parameter_id" TEXT, "how" TEXT, "first_ms" REAL, "case_id" TEXT);
INSERT INTO xr_responds VALUES (4608, 'Filter/Frequency@36', 'derives', 5.0, 'turn-1');
INSERT INTO xr_responds VALUES (4608, 'Filter/Frequency@36', 'derives', 9.0, 'turn-2');
INSERT INTO xr_responds VALUES (4864, 'Filter/Frequency@36', 'derives', 2.0, 'turn-1');
INSERT INTO xr_responds VALUES (5376, 'Filter/Frequency@36', 'signal', NULL, 'turn-1');
INSERT INTO xr_responds VALUES (4608, 'Filter/Q@38', 'signal', NULL, 'turn-3');
CREATE VIEW x_responds AS SELECT "entry", "parameter_id", "how", "first_ms", "case_id" FROM xr_responds;
CREATE TABLE xr_evidence ("entry" INTEGER, "kind" TEXT, "text" TEXT, "ref" TEXT);
INSERT INTO xr_evidence VALUES (4352, 'name', 'Convert filter cutoff', 'finding: example');
CREATE VIEW x_evidence AS SELECT "entry", "kind", "text", "ref" FROM xr_evidence;
CREATE TABLE xr_string ("address" INTEGER, "entry" INTEGER, "text" TEXT);
INSERT INTO xr_string VALUES (32768, 5120, 'example filter string');
CREATE VIEW x_string AS SELECT "address", "entry", "text" FROM xr_string;
CREATE TABLE xr_meta ("key" TEXT, "value" TEXT);
INSERT INTO xr_meta VALUES ('build_date', '2026-01-02T03:04:05Z');
INSERT INTO xr_meta VALUES ('core', 'dsp');
INSERT INTO xr_meta VALUES ('cpu', 'sharc');
INSERT INTO xr_meta VALUES ('image_sha256', '');
INSERT INTO xr_meta VALUES ('release', 'dt2-1.17');
INSERT INTO xr_meta VALUES ('views_version', '2');
CREATE VIEW x_meta AS SELECT "key", "value" FROM xr_meta;
CREATE VIRTUAL TABLE x_search USING fts5(kind UNINDEXED, entry UNINDEXED, id UNINDEXED, title, body, tokenize='trigram');
INSERT INTO x_search VALUES ('function', 4096, NULL, 'Voice block', '0x1000 FUN_1000
voice
Amp Decay Time DEC');
INSERT INTO x_search VALUES ('function', 4352, NULL, 'Convert filter cutoff', '0x1100 FUN_1100
Turns the knob word into a coefficient
Convert filter cutoff
Filter Frequency FREQ cutoff');
INSERT INTO x_search VALUES ('function', 4608, NULL, 'Convert knob value', '0x1200 FUN_1200
Filter Frequency FREQ cutoff
Filter Q Q resonance');
INSERT INTO x_search VALUES ('function', 4864, NULL, 'envelope or gain', '0x1300 FUN_1300
Filter Frequency FREQ cutoff');
INSERT INTO x_search VALUES ('function', 5120, NULL, 'FUN_1400', '0x1400 FUN_1400');
INSERT INTO x_search VALUES ('function', 5376, NULL, 'Filter', '0x1500 FUN_1500
Filter Frequency FREQ cutoff');
INSERT INTO x_search VALUES ('parameter', NULL, 'Filter/Frequency@36', 'Filter Frequency', 'FREQ
cutoff
track');
INSERT INTO x_search VALUES ('parameter', NULL, 'Filter/Q@38', 'Filter Q', 'Q
resonance
track');
INSERT INTO x_search VALUES ('parameter', NULL, 'Amp/Decay Time@52', 'Amp Decay Time', 'DEC
track');
INSERT INTO x_search VALUES ('string', 5120, NULL, 'example filter string', '0x8000');
