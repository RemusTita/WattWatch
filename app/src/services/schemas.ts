// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// zod schemas for every backend response (the /api/v1 contract). Responses are
// validated at the boundary, so a contract mismatch fails loudly in one place.
import { z } from 'zod';

export const roleSchema = z.enum(['admin', 'viewer']);

export const healthSchema = z.object({ status: z.literal('ok'), version: z.string() });

export const errorSchema = z.object({
  error: z.object({ code: z.string(), message: z.string() }),
});

export const userSchema = z.object({ id: z.number(), username: z.string(), role: roleSchema });

export const sessionSchema = z.object({
  token: z.string(),
  expires_at: z.string(),
  user: userSchema,
});
export type Session = z.infer<typeof sessionSchema>;

export const meSchema = userSchema.extend({ session_expires_at: z.string() });
export type Me = z.infer<typeof meSchema>;

export const authStatusSchema = z.object({ setup_required: z.boolean() });

export const codeInfoSchema = z.object({ kind: z.enum(['setup', 'invite']), role: roleSchema });
export type CodeInfo = z.infer<typeof codeInfoSchema>;

export const okSchema = z.object({ ok: z.literal(true) }).loose();

export const liveStatusSchema = z.enum(['live', 'stale', 'unavailable']);
export type LiveStatus = z.infer<typeof liveStatusSchema>;

export const snapshotSchema = z.object({
  type: z.literal('snapshot'),
  ts: z.string(),
  status: liveStatusSchema,
  power: z
    .object({
      voltage_v: z.number(),
      current_a: z.number(),
      active_w: z.number(),
      apparent_va: z.number(),
      power_factor: z.number(),
      frequency_hz: z.number(),
    })
    .nullable(),
  env: z
    .object({ temperature_c: z.number(), humidity_pct: z.number(), dew_point_c: z.number() })
    .nullable(),
  today: z.object({
    energy_kwh: z.number(),
    cost_gbp: z.number().nullable(),
    co2_kg: z.number().nullable(),
    usage_cost_gbp: z.number().optional(),
    unit_rate_p: z.number().optional(),
  }),
  active_alerts: z.number(),
});
export type Snapshot = z.infer<typeof snapshotSchema>;

export const historyPointSchema = z.object({ ts: z.string() }).catchall(z.number().nullable());
export type HistoryPoint = z.infer<typeof historyPointSchema>;

export const historySchema = z.object({
  from: z.string(),
  to: z.string(),
  resolution: z.string(),
  points: z.array(historyPointSchema),
});
export type History = z.infer<typeof historySchema>;

export const energySummarySchema = z.object({
  range: z.enum(['today', 'week', 'month', 'year']),
  from: z.string(),
  to: z.string(),
  days: z.number(),
  energy_kwh: z.number(),
  cost: z.object({ usage_gbp: z.number(), standing_gbp: z.number(), total_gbp: z.number() }),
  avg_unit_rate_p: z.number().nullable(),
  standing_charge_p: z.number(),
  peak: z.object({ w: z.number(), ts: z.string() }).nullable(),
  base_load_w: z.number().nullable(),
  co2_kg: z.number().nullable(),
  avg_intensity_g_per_kwh: z.number().nullable(),
  previous: z.object({ from: z.string(), to: z.string(), energy_kwh: z.number(), total_gbp: z.number() }),
  change_pct: z.number().nullable(),
  projected_month: z.object({ month: z.string(), total_gbp: z.number() }),
  daily_average: z.object({ energy_kwh: z.number(), total_gbp: z.number() }),
  buckets: z.array(z.object({ start: z.string(), energy_kwh: z.number(), cost_gbp: z.number() })),
});
export type EnergySummary = z.infer<typeof energySummarySchema>;
export type SummaryRange = EnergySummary['range'];

export const ratePeriodSchema = z.object({ valid_from: z.string(), valid_to: z.string().nullable(), pence: z.number() });

export const tariffSchema = z.object({
  source: z.enum(['octopus', 'manual']),
  product_code: z.string().nullable(),
  product_name: z.string().nullable(),
  region: z.string().nullable(),
  region_name: z.string().nullable(),
  tariff_code: z.string().nullable(),
  unit_rate_p: z.number(),
  standing_charge_p: z.number(),
  rates_valid_from: z.string().nullable(),
  unit_rates_today: z.array(ratePeriodSchema),
  fetched_at: z.string().nullable(),
  stale: z.boolean(),
  last_error: z.string().nullable(),
});
export type Tariff = z.infer<typeof tariffSchema>;

export const intensityPeriodSchema = z.object({
  from: z.string(),
  to: z.string(),
  forecast: z.number(),
  actual: z.number().nullable(),
  index: z.string(),
});

export const carbonCurrentSchema = z.object({
  region_name: z.string().nullable(),
  postcode: z.string().nullable(),
  from: z.string(),
  to: z.string(),
  intensity_g_per_kwh: z.number(),
  forecast: z.number(),
  actual: z.number().nullable(),
  index: z.string(),
  fetched_at: z.string().nullable(),
  stale: z.boolean(),
  attribution: z.string(),
});

const footprintSchema = z.object({
  energy_kwh: z.number(),
  co2_kg: z.number().nullable(),
  avg_intensity_g_per_kwh: z.number().nullable(),
});

export const carbonTodaySchema = z.object({
  region_name: z.string().nullable(),
  last_24h: z.array(intensityPeriodSchema),
  today: z.array(intensityPeriodSchema),
  cleanest: z.object({ from: z.string(), to: z.string(), avg_g_per_kwh: z.number() }).nullable(),
  footprint_today: footprintSchema,
  footprint_7_days: footprintSchema,
  fetched_at: z.string().nullable(),
  stale: z.boolean(),
  attribution: z.string(),
});

export const ruleKindSchema = z.enum(['high_power', 'high_temperature', 'high_humidity']);
export type RuleKind = z.infer<typeof ruleKindSchema>;

export const alertSchema = z.object({
  id: z.number(),
  rule: ruleKindSchema,
  unit: z.string(),
  active: z.boolean(),
  raised_at: z.string(),
  cleared_at: z.string().nullable(),
  value: z.number(),
  peak_value: z.number(),
  threshold: z.number(),
  clear_level: z.number(),
  acknowledged_at: z.string().nullable(),
});
export type Alert = z.infer<typeof alertSchema>;
export const alertListSchema = z.array(alertSchema);

export const ruleSchema = z.object({
  rule: ruleKindSchema,
  enabled: z.boolean(),
  threshold: z.number(),
  duration_s: z.number(),
  clear_level: z.number(),
  unit: z.string(),
  min_threshold: z.number(),
  max_threshold: z.number(),
});
export type Rule = z.infer<typeof ruleSchema>;
export const ruleListSchema = z.array(ruleSchema);

const cacheStatusSchema = z.object({ fetched_at: z.string().nullable(), stale: z.boolean(), last_error: z.string().nullable() });

export const systemStatusSchema = z.object({
  version: z.string(),
  ok: z.boolean(),
  source: z.object({
    last_error: z.string().nullable(),
    metering_chip_connected: z.boolean(),
  }),
  last_reading_age_s: z.number().nullable(),
  database_ok: z.boolean(),
  tariff: cacheStatusSchema.extend({ source: z.enum(['octopus', 'manual']) }),
  carbon: cacheStatusSchema,
  alerts: z.object({ rules_on: z.number(), active: z.number() }),
});
export type SystemStatus = z.infer<typeof systemStatusSchema>;

export const tariffSettingsSchema = z.object({
  mode: z.enum(['octopus', 'manual']),
  product_code: z.string(),
  region: z.string(),
  manual_unit_rate_p: z.number(),
  manual_standing_charge_p: z.number(),
  regions: z.array(z.object({ letter: z.string(), name: z.string() })),
});
export type TariffSettings = z.infer<typeof tariffSettingsSchema>;

export const productSchema = z.object({
  code: z.string(),
  display_name: z.string(),
  full_name: z.string(),
  is_variable: z.boolean(),
  is_green: z.boolean(),
});
export const productListSchema = z.array(productSchema);

export const createdInviteSchema = z.object({
  id: z.number(),
  code: z.string(),
  role: roleSchema,
  expires_at: z.string(),
});
export type CreatedInvite = z.infer<typeof createdInviteSchema>;

export const inviteListSchema = z.array(
  z.object({ id: z.number(), hint: z.string(), role: roleSchema, created_at: z.string(), expires_at: z.string() }),
);

export const carbonSettingsSchema = z.object({ postcode: z.string() });
