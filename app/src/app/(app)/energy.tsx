// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Energy and cost (design: "Energy"): period toggle, bar chart, cost split,
// comparison with the previous period, projected month and CO2 row.
import { useRouter } from 'expo-router';
import { useState } from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';

import { type Bar, BarChart } from '@/components/BarChart';
import { Icon } from '@/components/Icon';
import { Screen } from '@/components/Screen';
import { Card, Dot, EstimateTag, Label, Row, Segmented, text } from '@/components/ui';
import { changeText, pence, useEnergySummary, useTariff } from '@/services/energy';
import { clock, fixed, gbp, MONTH_NAMES, watts, weekday } from '@/services/format';
import type { EnergySummary, SummaryRange } from '@/services/schemas';
import { colors, fonts, radius } from '@/theme';

const OPTIONS = [
  { value: 'today', label: 'Today' },
  { value: 'week', label: 'Week' },
  { value: 'month', label: 'Month' },
  { value: 'year', label: 'Year' },
] as const;

const TITLES: Record<SummaryRange, string> = {
  today: 'Today',
  week: 'Last 7 days',
  month: 'This month',
  year: 'This year',
};

/** Bars for the chart: hours, weekdays, day numbers or month initials. */
function barsFor(summary: EnergySummary): { bars: Bar[]; labelEvery: number } {
  const range = summary.range;
  const bars = summary.buckets.map((b) => {
    const d = new Date(b.start);
    const label =
      range === 'today'
        ? String(d.getHours()).padStart(2, '0')
        : range === 'week'
          ? weekday(d)
          : range === 'month'
            ? String(d.getDate())
            : MONTH_NAMES[d.getMonth()].slice(0, 1);
    // Empty bars (no readings yet) carry no number.
    return { label, value: b.energy_kwh, valueLabel: b.energy_kwh > 0 ? fixed(b.energy_kwh, 1) : '' };
  });
  return { bars, labelEvery: range === 'today' ? 6 : range === 'month' ? 5 : 1 };
}

function Highlight({ label, value, note }: { label: string; value: string; note: string }) {
  return (
    <View style={styles.highlight}>
      <Text style={text.small}>{label}</Text>
      <Text style={styles.highlightValue}>{value}</Text>
      <Text style={text.small}>{note}</Text>
    </View>
  );
}

export default function Energy() {
  const router = useRouter();
  const [range, setRange] = useState<SummaryRange>('week');
  const summary = useEnergySummary(range);
  const tariff = useTariff();
  const s = summary.data;
  const t = tariff.data;

  const subtitle = t
    ? `${t.source === 'octopus' ? 'Octopus' : 'Manual'} rate ${pence(t.unit_rate_p)} per kWh · ${pence(t.standing_charge_p)} per day`
    : 'Usage and cost';
  const change = s ? changeText(s.change_pct, range) : null;
  const chart = s ? barsFor(s) : null;
  // Every day of the period carries a standing charge (counted by the backend).
  const days = s?.days ?? 0;
  const peakAt = s?.peak ? new Date(s.peak.ts) : null;

  return (
    <Screen title="Energy and cost" subtitle={subtitle}>
      <Segmented label="Period" options={OPTIONS} value={range} onChange={setRange} />

      <Card style={{ gap: 10, paddingBottom: 10 }}>
        <View style={styles.headRow}>
          <View style={{ gap: 2 }}>
            <Label>{TITLES[range]}</Label>
            <View style={styles.valueRow}>
              <Text style={styles.big}>{s ? fixed(s.energy_kwh, 1) : '–'}</Text>
              <Text style={styles.bigUnit}>kWh</Text>
            </View>
          </View>
          <View style={{ alignItems: 'flex-end', gap: 2, flexShrink: 1 }}>
            <Text style={styles.cost}>{s ? gbp(s.cost.total_gbp) : '–'}</Text>
            {change ? (
              <Text style={[styles.change, { color: change.good ? colors.good : colors.danger }]}>{change.text}</Text>
            ) : null}
          </View>
        </View>
        {chart && chart.bars.length ? (
          <BarChart
            bars={chart.bars}
            labelEvery={chart.labelEvery}
            showValues={chart.bars.length <= 12}
            label={`Energy used per ${range === 'today' ? 'hour' : range === 'year' ? 'month' : 'day'} in kilowatt hours: ${chart.bars
              .map((b) => `${b.label} ${b.valueLabel}`)
              .join(', ')}`}
          />
        ) : (
          <Text style={text.small}>{summary.isLoading ? 'Loading…' : 'No readings for this period yet.'}</Text>
        )}
        {summary.isError ? <Text style={text.error}>Could not load the energy summary</Text> : null}
      </Card>

      {s ? (
        <Card style={{ gap: 0, paddingVertical: 6 }}>
          <Row
            first
            minHeight={40}
            label={`Usage · ${fixed(s.energy_kwh, 1)} kWh × ${s.avg_unit_rate_p != null ? pence(s.avg_unit_rate_p) : '–'}`}
            value={gbp(s.cost.usage_gbp)}
          />
          <Row
            first
            minHeight={40}
            label={`Standing charge · ${days} ${days === 1 ? 'day' : 'days'} × ${pence(s.standing_charge_p)}`}
            value={gbp(s.cost.standing_gbp)}
          />
          <Row minHeight={40} bold label="Total" value={gbp(s.cost.total_gbp)} />
          <Row
            label={
              <View style={styles.inline}>
                <Text style={text.muted13}>Projected for {s.projected_month.month}</Text>
                <EstimateTag />
              </View>
            }
            value={gbp(s.projected_month.total_gbp, 0)}
          />
          <Pressable style={styles.co2} accessibilityRole="link" onPress={() => router.navigate('/carbon')}>
              <View style={styles.inline}>
                <Dot color={colors.good} />
                <Text style={text.muted13}>
                  {s.avg_intensity_g_per_kwh != null
                    ? `CO₂ · ${fixed(s.energy_kwh, 1)} kWh × ${Math.round(s.avg_intensity_g_per_kwh)} g avg`
                    : 'CO₂ · grid carbon'}
                </Text>
              </View>
              <View style={styles.inline}>
                <Text style={styles.mono}>{s.co2_kg != null ? `${fixed(s.co2_kg, 1)} kg` : '–'}</Text>
                <Icon name="chevronRight" size={18} color={colors.muted} />
              </View>
          </Pressable>
        </Card>
      ) : null}

      {s ? (
        <View style={styles.highlights}>
          <Highlight
            label="Peak power"
            value={s.peak ? `${watts(s.peak.w)} W` : '–'}
            note={peakAt ? `${weekday(peakAt)} ${clock(peakAt)}` : ''}
          />
          <Highlight label="Base load" value={s.base_load_w != null ? `${watts(s.base_load_w)} W` : '–'} note="overnight" />
          <Highlight
            label="Daily average"
            value={gbp(s.daily_average.total_gbp)}
            note={`${fixed(s.daily_average.energy_kwh, 1)} kWh`}
          />
        </View>
      ) : null}
    </Screen>
  );
}

const styles = StyleSheet.create({
  headRow: { flexDirection: 'row', alignItems: 'flex-end', justifyContent: 'space-between', gap: 12 },
  valueRow: { flexDirection: 'row', alignItems: 'baseline', gap: 4 },
  big: { fontFamily: fonts.monoMedium, fontSize: 32, letterSpacing: -0.6, color: colors.text },
  bigUnit: { fontFamily: fonts.sans, fontSize: 15, color: colors.muted },
  cost: { fontFamily: fonts.monoMedium, fontSize: 22, color: colors.accent },
  change: { fontFamily: fonts.sansMedium, fontSize: 12, textAlign: 'right' },
  inline: { flexDirection: 'row', alignItems: 'center', gap: 8, flexShrink: 1 },
  co2: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    minHeight: 44,
    borderTopWidth: 1,
    borderTopColor: colors.border,
  },
  mono: { fontFamily: fonts.mono, fontSize: 15, color: colors.text },
  highlights: { flexDirection: 'row', gap: 12 },
  highlight: {
    flex: 1,
    backgroundColor: colors.card,
    borderWidth: 1,
    borderColor: colors.border,
    borderRadius: radius.tile,
    padding: 12,
    gap: 4,
  },
  highlightValue: { fontFamily: fonts.monoMedium, fontSize: 17, color: colors.text },
});
