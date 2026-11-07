// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Grid carbon (design: "Carbon"): intensity now with a 24-hour chart, the
// household's estimated CO2, the cleanest hours and the CC BY 4.0 attribution.
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { StyleSheet, Text, View } from 'react-native';

import { LineChart } from '@/components/LineChart';
import { Screen } from '@/components/Screen';
import { errorMessage } from '@/components/forms';
import { Button, Card, EstimateTag, Field, Label, Pill, Row, StatusLine, text } from '@/components/ui';
import { useApi, useAuth, useAuthedQuery } from '@/services/auth';
import { carbonSettingsSchema } from '@/services/schemas';
import { indexLabel, indexTone, useCarbonCurrent, useCarbonToday } from '@/services/carbon';
import { clock, fixed, timeLabels } from '@/services/format';
import { useNow } from '@/services/useNow';
import { colors, fonts } from '@/theme';

function RegionEditor({ postcode }: { postcode: string }) {
  const api = useApi();
  const qc = useQueryClient();
  const [value, setValue] = useState(postcode);
  const save = useMutation({
    mutationFn: () => api.put('/settings/carbon', carbonSettingsSchema, { postcode: value }),
    onSuccess: (s) => {
      setValue(s.postcode);
      qc.setQueryData(['carbon-settings'], s);
      // The backend fetches the new region in the background.
      setTimeout(() => void qc.invalidateQueries({ queryKey: ['carbon-current'] }), 2000);
      setTimeout(() => void qc.invalidateQueries({ queryKey: ['carbon-today'] }), 2000);
    },
  });
  return (
    <Card style={{ gap: 10 }}>
      <Label>Region</Label>
      <Field
        label="Postcode area (first part, empty for national)"
        value={value}
        onChangeText={setValue}
        autoCapitalize="characters"
        placeholder="MK40"
      />
      {save.isError ? <StatusLine tone="bad">{errorMessage(save.error)}</StatusLine> : null}
      {save.isSuccess ? <StatusLine tone="good">Saved{value ? ` · ${value}` : ' · national'}</StatusLine> : null}
      <Button variant="secondary" title="Save region" loading={save.isPending} onPress={() => save.mutate()} />
    </Card>
  );
}

export default function Carbon() {
  const api = useApi();
  const { user } = useAuth();
  const settings = useAuthedQuery({
    queryKey: ['carbon-settings'],
    queryFn: () => api.get('/settings/carbon', carbonSettingsSchema),
    enabled: user?.role === 'admin',
  });
  const current = useCarbonCurrent();
  const today = useCarbonToday();
  const c = current.data;
  const t = today.data;

  const series = (t?.last_24h ?? []).map((p) => ({ t: Date.parse(p.from), v: p.actual ?? p.forecast }));
  const to = useNow(60_000);
  const from = to - 86_400_000;
  const values = series.map((s) => s.v);
  const lo = values.length ? Math.min(...values) : 0;
  const hi = values.length ? Math.max(...values) : 0;
  const unavailable = current.isError && !c;

  return (
    <Screen
      title="Grid carbon"
      subtitle="UK Carbon Intensity"
      back={{ href: '/energy', label: 'Energy' }}
    >
      <Card style={{ gap: 6, paddingBottom: 10 }}>
        <View style={styles.between}>
          <Label>Grid carbon now</Label>
          {c ? <Pill tone={indexTone(c.index)}>{indexLabel(c.index)}</Pill> : null}
        </View>
        <View style={styles.valueRow}>
          <Text style={styles.big}>{c ? Math.round(c.intensity_g_per_kwh) : '–'}</Text>
          <Text style={styles.unit}>gCO₂ per kWh</Text>
        </View>
        {c ? (
          <Text style={text.small}>
            {c.region_name ?? 'Great Britain'} · {clock(new Date(c.from))} to {clock(new Date(c.to))} ·{' '}
            {c.actual != null ? `measured (forecast ${Math.round(c.forecast)})` : 'forecast'}
          </Text>
        ) : (
          <Text style={text.small}>
            {unavailable ? 'The Carbon Intensity API has not been reached yet.' : 'Loading…'}
          </Text>
        )}
        <View style={{ marginTop: 4 }}>
          <LineChart
            data={series}
            from={from}
            to={to}
            color={colors.good}
            height={116}
            xLabels={timeLabels(from, to)}
            label={
              values.length
                ? `Grid carbon intensity over the last 24 hours, lowest ${Math.round(lo)} grams, highest ${Math.round(hi)} grams${c ? `, ${Math.round(c.intensity_g_per_kwh)} now` : ''}`
                : 'Grid carbon intensity chart, no data yet'
            }
          />
        </View>
      </Card>

      {t ? (
        <Card style={{ gap: 0, paddingVertical: 6 }}>
          <Row
            first
            label={`Today · ${fixed(t.footprint_today.energy_kwh, 2)} kWh${
              t.footprint_today.avg_intensity_g_per_kwh != null ? ` × ${t.footprint_today.avg_intensity_g_per_kwh} g` : ''
            }`}
            value={t.footprint_today.co2_kg != null ? `${fixed(t.footprint_today.co2_kg, 2)} kg` : '–'}
          />
          <Row
            label={`Last 7 days · ${fixed(t.footprint_7_days.energy_kwh, 1)} kWh`}
            right={
              <View style={styles.inline}>
                <EstimateTag />
                <Text style={styles.mono}>
                  {t.footprint_7_days.co2_kg != null ? `${fixed(t.footprint_7_days.co2_kg, 1)} kg` : '–'}
                </Text>
              </View>
            }
          />
          <Row
            label="Cleanest hours today"
            right={
              <Text style={[styles.mono, { fontSize: 13 }]}>
                {t.cleanest ? `${clock(new Date(t.cleanest.from))} to ${clock(new Date(t.cleanest.to))}` : '–'}
              </Text>
            }
          />
        </Card>
      ) : null}

      {settings.data ? <RegionEditor key={settings.data.postcode} postcode={settings.data.postcode} /> : null}

      <Text style={styles.footer}>
        Data from the UK Carbon Intensity API (National Energy System Operator), licensed CC BY 4.0
        {t?.fetched_at ? `, updated ${clock(new Date(t.fetched_at))}` : ''}.
        {t?.stale ? ' Showing cached data; the API could not be reached recently.' : ''} CO₂ is estimated as kWh × grid
        intensity.
      </Text>
    </Screen>
  );
}

const styles = StyleSheet.create({
  between: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' },
  valueRow: { flexDirection: 'row', alignItems: 'baseline', gap: 6 },
  big: { fontFamily: fonts.monoMedium, fontSize: 44, lineHeight: 50, letterSpacing: -0.9, color: colors.text },
  unit: { fontFamily: fonts.sans, fontSize: 16, color: colors.muted },
  inline: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  mono: { fontFamily: fonts.mono, fontSize: 15, color: colors.text },
  footer: { fontFamily: fonts.sans, fontSize: 12, lineHeight: 17, color: colors.muted, paddingHorizontal: 4 },
});
