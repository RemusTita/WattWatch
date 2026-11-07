// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Power (design: "Power"): range toggle, power chart with now/average/peak,
// and a current chart. There is no voltage chart: the device does not
// measure voltage.
import { useState } from 'react';
import { StyleSheet, Text, View } from 'react-native';

import { LineChart } from '@/components/LineChart';
import { Screen } from '@/components/Screen';
import { Card, Dot, Segmented, text } from '@/components/ui';
import { ago, clock, fixed, timeLabels, watts } from '@/services/format';
import { axisTicks, RANGES, type RangeKey, series, shortNumber, stats, useHistory } from '@/services/history';
import { displayState, useLive } from '@/services/LiveProvider';
import { useNow } from '@/services/useNow';
import { colors, fonts } from '@/theme';

const OPTIONS = (['5m', '1h', '24h'] as const).map((k) => ({ value: k, label: RANGES[k].label }));
// No voltage: the device does not measure it (the backend uses a fixed 220 V).
const METRICS = ['active_w', 'max_active_w', 'current_a', 'max_current_a'];

function Stat({ label, value, color = colors.text, flex = 1 }: { label: string; value: string; color?: string; flex?: number }) {
  return (
    <View style={{ flex, gap: 2 }}>
      <Text style={text.small}>{label}</Text>
      <Text style={[styles.stat, { color }]}>{value}</Text>
    </View>
  );
}

export default function Power() {
  const [range, setRange] = useState<RangeKey>('1h');
  const { snapshot, connection, receivedAt } = useLive();
  const now = useNow();
  const history = useHistory(range, METRICS);
  const state = displayState(connection, snapshot?.status, receivedAt, now);

  const to = history.data ? Date.parse(history.data.to) : now;
  const from = to - RANGES[range].ms;
  const power = series(history.data?.points, 'active_w');
  const peaks = series(history.data?.points, 'max_active_w');
  const current = series(history.data?.points, 'current_a');
  const currentPeaks = series(history.data?.points, 'max_current_a');
  const p = snapshot?.power;

  const ps = stats(power);
  const peak = stats(peaks);
  const cpeak = stats(currentPeaks);
  const ticks = axisTicks(Math.max(peak?.max ?? 0, ps?.max ?? 0, 100));

  const subtitle =
    state === 'offline'
      ? 'Offline · reconnecting'
      : snapshot && snapshot.status !== 'unavailable'
        ? `${state === 'live' ? 'Live' : 'Stale'} · updated ${ago(Date.parse(snapshot.ts), now)}`
        : 'Waiting for data';

  return (
    <Screen title="Power" subtitle={subtitle}>
      <Segmented label="Time range" options={OPTIONS} value={range} onChange={setRange} />

      <Card style={{ gap: 12, paddingBottom: 10 }}>
        <View style={{ flexDirection: 'row', gap: 12 }}>
          <Stat label="Now" value={p ? `${watts(p.active_w)} W` : '–'} color={colors.accent} />
          <Stat label="Average" value={ps ? `${watts(ps.avg)} W` : '–'} />
          <Stat
            label={peak ? `Peak at ${clock(new Date(peak.maxAt))}` : 'Peak'}
            value={peak ? `${watts(peak.max)} W` : '–'}
            flex={1.2}
          />
        </View>
        <LineChart
          data={power}
          from={from}
          to={to}
          color={colors.accent}
          height={172}
          area
          yMin={0}
          yMax={ticks[ticks.length - 1]}
          yTicks={ticks.map((v) => ({ value: v, label: shortNumber(v) }))}
          xLabels={timeLabels(from, to)}
          label={
            ps && peak
              ? `Active power over the last ${RANGES[range].label}: average ${watts(ps.avg)} watts, peak ${watts(peak.max)} watts at ${clock(new Date(peak.maxAt))}`
              : 'Active power chart, no data yet'
          }
        />
        {history.isError ? <Text style={text.error}>Could not load history</Text> : null}
      </Card>


      <Card style={{ gap: 8, paddingVertical: 12 }}>
        <View style={styles.chartHead}>
          <View style={styles.legend}>
            <Dot color={colors.current} />
            <Text style={text.muted13}>Current</Text>
          </View>
          <View style={styles.headRight}>
            <Text style={text.small}>{cpeak ? `peak ${fixed(cpeak.max, 1)} A` : ''}</Text>
            <Text style={styles.headValue}>{p ? `${fixed(p.current_a, 2)} A` : '–'}</Text>
          </View>
        </View>
        <LineChart
          data={current}
          from={from}
          to={to}
          color={colors.current}
          height={56}
          yMin={0}
          label={cpeak ? `Current over the last ${RANGES[range].label}, peaking at ${fixed(cpeak.max, 1)} amps` : 'Current chart'}
        />
      </Card>

    </Screen>
  );
}

const styles = StyleSheet.create({
  stat: { fontFamily: fonts.monoMedium, fontSize: 20 },
  chartHead: { flexDirection: 'row', alignItems: 'baseline', justifyContent: 'space-between' },
  legend: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  headRight: { flexDirection: 'row', alignItems: 'baseline', gap: 12 },
  headValue: { fontFamily: fonts.monoMedium, fontSize: 18, color: colors.text },
});
