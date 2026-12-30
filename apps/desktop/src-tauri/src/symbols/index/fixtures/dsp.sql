-- Made-up rows of a DSP database, written by hand over schema.sql. No firmware data. The test sets image_sha256.
INSERT INTO xr_meta VALUES ('cpu', 'sharc'), ('release', 'dt2-1.17'), ('image_sha256', ''),
  ('build_date', '2026-01-02T03:04:05Z');

-- entry, size, name, label, name_source, mark, carried_from_release, carried_from_entry, role, text,
-- insns, cost, pair_release, pair_entry
INSERT INTO xr_function VALUES
  (0x1000, 64, 'Voice block', NULL, 'declared', 'sure', NULL, NULL, 'voice', NULL, 20, 20, NULL, NULL),
  (0x1100, 64, 'Convert filter cutoff', NULL, 'finding', 'sure', NULL, NULL, NULL,
   'Turns the knob word into a coefficient', 64, 64, 'dn2-1.12', 0x2100),
  (0x1200, 64, 'Convert knob value', NULL, 'observed', 'guess', NULL, NULL, NULL, NULL, 20, 20, NULL, NULL),
  (0x1300, 64, NULL, 'envelope or gain', NULL, NULL, NULL, NULL, NULL, NULL, 20, NULL, NULL, NULL),
  (0x1400, 64, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, 20, 20, NULL, NULL),
  (0x1500, 64, 'Filter', NULL, 'carried', 'guess', 'dt2-1.16', 0x1490, NULL, NULL, 20, 20, NULL, NULL);

-- from_entry, to_entry, to_addr, kind, site
INSERT INTO xr_edge VALUES
  (0x1000, 0x1100, 0x1100, 'call', 0x1004),
  (0x1100, 0x1200, 0x1200, 'call', 0x1108),
  (0x1100, 0x1200, 0x1200, 'call', 0x110c),
  (0x1100, NULL, NULL, 'indirect_call', 0x1110),
  (0x1100, NULL, 0x9999, 'call', 0x1114),
  (NULL, 0x1100, 0x1100, 'call', 0x3000),
  (0x1200, 0x1500, 0x1500, 'jump', 0x1210);

-- id, page, name, short, scope, alias
INSERT INTO xr_parameter VALUES
  ('Filter/Frequency@36', 'Filter', 'Frequency', 'FREQ', 'track', 'cutoff'),
  ('Filter/Q@38', 'Filter', 'Q', 'Q', 'track', 'resonance'),
  ('Amp/Decay Time@52', 'Amp', 'Decay Time', 'DEC', 'track', NULL);

-- entry, parameter_id, how
INSERT INTO xr_reads VALUES
  (0x1100, 'Filter/Frequency@36', 'direct load of its frame word'),
  (0x1000, 'Amp/Decay Time@52', 'direct load of its frame word');

-- entry, parameter_id, case_id, how, first_ms: how and first_ms are the same on every case of a pair
INSERT INTO xr_responds VALUES
  (0x1200, 'Filter/Frequency@36', 'turn-1', 'derives', 5.0),
  (0x1200, 'Filter/Frequency@36', 'turn-2', 'derives', 5.0),
  (0x1300, 'Filter/Frequency@36', 'turn-1', 'derives', 2.0),
  (0x1500, 'Filter/Frequency@36', 'turn-1', 'signal', NULL),
  (0x1200, 'Filter/Q@38', 'turn-3', 'signal', NULL);

-- entry, kind, text, ref
INSERT INTO xr_evidence VALUES (0x1100, 'name', 'Convert filter cutoff', 'finding: example'),
  (0x1400, 'ai_note', 'mixer: adds two buffers', 'written by AI for dt2-1.16 0x001000, confidence low');

-- address, entry, text
INSERT INTO xr_string VALUES (0x8000, 0x1400, 'example filter string');

-- kind, entry, id, title, body: a title is the name, else the label, else FUN_
INSERT INTO x_search VALUES
  ('function', 0x1000, NULL, 'Voice block', '0x1000 FUN_1000 voice Amp Decay Time DEC'),
  ('function', 0x1100, NULL, 'Convert filter cutoff',
   '0x1100 FUN_1100 Turns the knob word into a coefficient Filter Frequency FREQ cutoff'),
  ('function', 0x1200, NULL, 'Convert knob value', '0x1200 FUN_1200 Filter Frequency FREQ cutoff'),
  ('function', 0x1300, NULL, 'envelope or gain', '0x1300 FUN_1300 Filter Frequency FREQ cutoff'),
  ('function', 0x1400, NULL, 'FUN_1400', '0x1400 FUN_1400'),
  ('function', 0x1500, NULL, 'Filter', '0x1500 FUN_1500 Filter Frequency FREQ cutoff'),
  ('parameter', NULL, 'Filter/Frequency@36', 'Filter Frequency', 'FREQ cutoff track'),
  ('parameter', NULL, 'Filter/Q@38', 'Filter Q', 'Q resonance track'),
  ('parameter', NULL, 'Amp/Decay Time@52', 'Amp Decay Time', 'DEC track'),
  ('string', 0x1400, NULL, 'example filter string', '0x8000'),
  ('ai_note', 0x1400, NULL, '', 'mixer: adds two buffers');
