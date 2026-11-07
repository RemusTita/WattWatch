// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Environment (design: "Environment"): temperature and humidity over 24 hours
// or 7 days, low and high, dew point and sensor status.
import { useState } from 'react';
import { StyleSheet, Text, View } from 'react-native';

import { LineChart } from '@/components/LineChart';
import { Screen } from '@/components/Screen';
import { Card, Dot, Segmented, text } from '@/components/ui';
import { ago, fixed, timeLabels, weekday } from '@/services/format';
import { RANGES, series, stats, useHistory } from '@/services/history';
import { displayState, useLive } from '@/services/LiveProvider';
import { useNow } from '@/services/useNow';
import { colors, fonts, radius } from '@/theme';

const OPTIONS = [
  { value: '24h', label: '24 hours' },
  { value: '7d', label: '7 days' },
] as const;
type Range = (typeof OPTIONS)[number]['value'];

/** Weekday labels for a 7-day chart, the last one "now". */
function dayLabels(from: number, to: number, count = 5): string[] {
  return Array.from({ length: count }, (_, i) =>
    i === count - 1 ? 'now' : weekday(new Date(from + ((to - from) * i) / (count - 1))),
  );
}

function EnvCard({
  label,
  color,
  unit,
  current,
  data,
  from,
  to,
  decimals,
  xLabels,
  describe,
}: {
  label: string;
  color: string;
  unit: string;
  current: number | undefined;
  data: { t: number; v: number }[];
  from: number;
  to: number;
  decimals: number;
  xLabels: string[];
  describe: string;
}) {
  const s = stats(data);
  return (
    <Card style={{ gap: 8, paddingBottom: 10 }}>
      <View style={styles.head}>
        <View style={{ gap: 2 }}>
          <View style={styles.inline}>
            <Dot color={color} />
            <Text style={text.muted13}>{label}</Text>
          </View>
          <View style={styles.valueRow}>
            <Text style={styles.big}>{current !== undefined ? fixed(current, 1) : '–'}</Text>
            <Text style={styles.unit}>{unit}</Text>
          </View>
        </View>
        <Text style={[text.small, { paddingBottom: 6 }]}>
          {s ? `Low ${fixed(s.min, decimals)} · High ${fixed(s.max, decimals)}` : ''}
        </Text>
      </View>
      <LineChart
        data={data}
        from={from}
        to={to}
        color={color}
        height={104}
        xLabels={xLabels}
        label={
          s
            ? `${describe}, lowest ${fixed(s.min, decimals)}, highest ${fixed(s.max, decimals)}${current !== undefined ? `, ${fixed(current, 1)} now` : ''}`
            : `${describe}, no data yet`
        }
      />
    </Card>
  );
}

export default function Climate() {
  const [range, setRange] = useState<Range>('24h');
  const { snapshot, connection, receivedAt } = useLive();
  const now = useNow();
  const history = useHistory(range, ['temperature_c', 'humidity_pct']);
  const state = displayState(connection, snapshot?.status, receivedAt, now);
  const env = snapshot?.env ?? undefined;

  const to = history.data ? Date.parse(history.data.to) : now;
  const from = to - RANGES[range].ms;
  const labels = range === '24h' ? timeLabels(from, to) : dayLabels(from, to);
  const period = range === '24h' ? 'the last 24 hours' : 'the last 7 days';
  const sensor =
    state === 'live'
      ? { text: 'Sensor OK', color: colors.good }
      : state === 'stale'
        ? { text: 'No fresh data', color: colors.accent }
        : { text: 'Offline', color: colors.danger };

  return (
    <Screen
      title="Environment"
      subtitle={
        snapshot && snapshot.status !== 'unavailable'
          ? `Temperature and humidity · updated ${ago(Date.parse(snapshot.ts), now)}`
          : 'Temperature and humidity'
      }
    >
      <Segmented label="Time range" options={OPTIONS} value={range} onChange={setRange} />
      <EnvCard
        label="Temperature"
        color={colors.temperature}
        unit="°C"
        current={env?.temperature_c}
        data={series(history.data?.points, 'temperature_c')}
        from={from}
        to={to}
        decimals={1}
        xLabels={labels}
        describe={`Temperature over ${period} in degrees`}
      />
      <EnvCard
        label="Relative humidity"
        color={colors.humidity}
        unit="%RH"
        current={env?.humidity_pct}
        data={series(history.data?.points, 'humidity_pct')}
        from={from}
        to={to}
        decimals={0}
        xLabels={labels}
        describe={`Relative humidity over ${period} in percent`}
      />
      {history.isError ? <Text style={text.error}>Could not load history</Text> : null}
      <View style={styles.grid}>
        <View style={styles.tile}>
          <Text style={text.muted13}>Dew point</Text>
          <View style={styles.valueRow}>
            <Text style={styles.tileValue}>{env ? fixed(env.dew_point_c, 1) : '–'}</Text>
            <Text style={[styles.unit, { fontSize: 14 }]}>°C</Text>
          </View>
          <Text style={text.small}>calculated, not measured</Text>
        </View>
        <View style={styles.tile}>
          <Text style={text.muted13}>Sensor</Text>
          <View style={[styles.inline, { minHeight: 31 }]}>
            <Dot color={sensor.color} />
            <Text style={styles.sensor}>{sensor.text}</Text>
          </View>
          <Text style={text.small}>SHT45</Text>
        </View>
      </View>
    </Screen>
  );
}

const styles = StyleSheet.create({
  head: { flexDirection: 'row', alignItems: 'flex-end', justifyContent: 'space-between' },
  inline: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  valueRow: { flexDirection: 'row', alignItems: 'baseline', gap: 4 },
  big: { fontFamily: fonts.monoMedium, fontSize: 32, letterSpacing: -0.6, color: colors.text },
  unit: { fontFamily: fonts.sans, fontSize: 15, color: colors.muted },
  grid: { flexDirection: 'row', gap: 12 },
  tile: {
    flex: 1,
    backgroundColor: colors.card,
    borderWidth: 1,
    borderColor: colors.border,
    borderRadius: radius.tile,
    paddingHorizontal: 14,
    paddingVertical: 12,
    gap: 4,
  },
  tileValue: { fontFamily: fonts.monoMedium, fontSize: 22, color: colors.text },
  sensor: { fontFamily: fonts.sansSemiBold, fontSize: 16, color: colors.text },
});
