-- Estimated CO2 per day in grams (F21): half-hour kWh x grid intensity.
ALTER TABLE rollup_daily ADD COLUMN co2_g REAL;
