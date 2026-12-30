-- Made-up rows of a main OS database, written by hand over schema.sql. No firmware data.
INSERT INTO xr_meta VALUES ('cpu', 'coldfire'), ('release', 'dt2-1.17'), ('image_sha256', ''),
  ('build_date', '2026-01-02T03:04:05Z'),
  ('missing:x_reads', 'no ColdFire analysis records who reads a parameter'),
  ('missing:x_responds', 'none found in this database'),
  ('missing:x_function.cost', 'no static estimate for ColdFire code'),
  ('missing:x_edge.unresolved', 'a call through a register that Ghidra did not resolve has no row');

INSERT INTO xr_function VALUES
  (0x40001000, 64, 'Build the audio frame', NULL, 'declared', 'sure', NULL, NULL, NULL, NULL, 20, NULL, NULL, NULL),
  (0x40002000, 64, 'Filter page', NULL, 'symbol', 'guess', NULL, NULL, NULL, NULL, 20, NULL, NULL, NULL);

INSERT INTO xr_edge VALUES (0x40002000, 0x40001000, 0x40001000, 'call', 0x40002004);

INSERT INTO xr_parameter VALUES
  ('Filter/Frequency@36', 'Filter', 'Frequency', 'FREQ', 'track', 'cutoff'),
  ('Filter/Q@38', 'Filter', 'Q', 'Q', 'track', 'resonance'),
  ('Amp/Decay Time@52', 'Amp', 'Decay Time', 'DEC', 'track', NULL);

INSERT INTO x_search VALUES
  ('function', 0x40001000, NULL, 'Build the audio frame', '0x40001000 FUN_40001000'),
  ('function', 0x40002000, NULL, 'Filter page', '0x40002000 FUN_40002000'),
  ('parameter', NULL, 'Filter/Frequency@36', 'Filter Frequency', 'FREQ cutoff track'),
  ('parameter', NULL, 'Filter/Q@38', 'Filter Q', 'Q resonance track'),
  ('parameter', NULL, 'Amp/Decay Time@52', 'Amp Decay Time', 'DEC track');
