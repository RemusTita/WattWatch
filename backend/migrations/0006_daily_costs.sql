-- Per-day costs (F18), computed from half-hour energy and the rates valid at
-- the time. NULL until computed. Pence including VAT.

ALTER TABLE rollup_daily ADD COLUMN usage_cost_p REAL;
ALTER TABLE rollup_daily ADD COLUMN standing_charge_p REAL;
