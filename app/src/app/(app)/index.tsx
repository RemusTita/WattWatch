// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Dashboard (design: "Dashboard"): power headline with a 5-minute sparkline,
// live tiles and today's energy and cost.
import { Link, useRouter } from 'expo-router';
import { Pressable, StyleSheet, Text, View } from 'react-native';

import { Icon } from '@/components/Icon';
import { LiveBadge } from '@/components/LiveBadge';
import { Screen } from '@/components/Screen';
import { Sparkline } from '@/components/Sparkline';
import { Tile, TileGrid } from '@/components/Tile';
import { Card, Dot, Label, Value, text } from '@/components/ui';
import { indexColor, indexLabel, useCarbonCurrent } from '@/services/carbon';
import { pence, useEnergySummary } from '@/services/energy';
import { ago, fixed, gbp, shortDate, watts } from '@/services/format';
import { displayState, useLive } from '@/services/LiveProvider';
import { useNow } from '@/services/useNow';
import { colors, fonts } from '@/theme';

const DASH = '–';

export default function Dashboard() {
  const { snapshot, connection, receivedAt, power, activeAlerts } = useLive();
  const now = useNow();
  const state = displayState(connection, snapshot?.status, receivedAt, now);
  const p = snapshot?.power;
  const env = snapshot?.env;
  const today = snapshot?.today;
  const updated = snapshot && snapshot.status !== 'unavailable' ? `updated ${ago(Date.parse(snapshot.ts), now)}` : 'waiting for data';
  const values = power.map((pt) => pt.w);
  const powerAlert = activeAlerts.some((a) => a.rule === 'high_power');
  const month = useEnergySummary('month');
  const carbon = useCarbonCurrent();
  const router = useRouter();

  return (
    <Screen
      title="Dashboard"
      subtitle={`${shortDate(new Date(now))} · ${state === 'offline' ? 'offline, reconnecting' : updated}`}
    >
      <Card style={styles.powerCard}>
        <View style={styles.between}>
          <Label>Power now</Label>
          <LiveBadge state={state} />
        </View>
        <View style={styles.headline}>
          <Text
            style={[styles.big, powerAlert && { color: colors.danger }, state !== 'live' && { color: colors.muted }]}
          >
            {p ? watts(p.active_w) : DASH}
          </Text>
          <Text style={styles.bigUnit}>W</Text>
        </View>
        <Sparkline
          values={values}
          color={powerAlert ? colors.danger : colors.accent}
          label={
            values.length
              ? `Power over the last 5 minutes, between ${watts(Math.min(...values))} and ${watts(Math.max(...values))} watts`
              : 'Power over the last 5 minutes, no data yet'
          }
        />
        <View style={styles.between}>
          <Text style={text.small}>5 min ago</Text>
          <Text style={text.small}>now</Text>
        </View>
      </Card>

      {/* No voltage tile: the device does not measure voltage. */}
      <TileGrid columns={3}>
        <Tile label="Current" value={p ? fixed(p.current_a, 2) : DASH} unit="A" dot={colors.current} />
        <Tile label="Temperature" value={env ? fixed(env.temperature_c, 1) : DASH} unit="°C" dot={colors.temperature} />
        <Tile label="Humidity" value={env ? fixed(env.humidity_pct, 1) : DASH} unit="%RH" dot={colors.humidity} />
      </TileGrid>

      <Card style={{ gap: 10 }}>
        <View style={styles.between}>
          <Label>Today</Label>
          <Link href="/energy" style={[text.link, styles.detailsLink]}>
            Energy details
          </Link>
        </View>
        <View style={styles.todayRow}>
          <View style={styles.todayCol}>
            <Value value={today ? fixed(today.energy_kwh, 2) : DASH} unit="kWh" size={28} unitSize={14} />
            <Text style={text.small}>Energy used</Text>
          </View>
          <View style={styles.vr} />
          <View style={styles.todayCol}>
            <Value value={today?.usage_cost_gbp != null ? gbp(today.usage_cost_gbp) : DASH} size={28} />
            <Text style={text.small}>
              {today?.unit_rate_p != null ? `Usage cost at ${pence(today.unit_rate_p)}` : 'Usage cost'}
            </Text>
          </View>
        </View>
        {month.data ? (
          <Text style={[text.small, styles.monthLine]}>
            This month {gbp(month.data.cost.total_gbp)} including standing charge
          </Text>
        ) : null}
        {carbon.data ? (
          <Pressable accessibilityRole="link" onPress={() => router.navigate('/carbon')} style={styles.carbonRow}>
            <View style={styles.inline}>
              <Dot color={indexColor(carbon.data.index)} />
              <Text style={text.muted13}>
                <Text style={{ color: colors.text }}>
                  Grid {Math.round(carbon.data.intensity_g_per_kwh)} g/kWh · {indexLabel(carbon.data.index)}
                </Text>
              </Text>
            </View>
            <View style={styles.inline}>
              <Text style={text.muted13}>
                {today?.co2_kg != null ? `${fixed(today.co2_kg, 2)} kg CO₂ today` : 'CO₂ today'}
              </Text>
              <Icon name="chevronRight" size={18} color={colors.muted} />
            </View>
          </Pressable>
        ) : null}
      </Card>
    </Screen>
  );
}

const styles = StyleSheet.create({
  powerCard: { paddingTop: 14, paddingBottom: 12, gap: 2 },
  between: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' },
  headline: { flexDirection: 'row', alignItems: 'baseline', gap: 6, marginBottom: 2 },
  big: { fontFamily: fonts.monoMedium, fontSize: 56, lineHeight: 62, letterSpacing: -1.1, color: colors.text },
  bigUnit: { fontFamily: fonts.sans, fontSize: 20, color: colors.muted },
  detailsLink: { paddingVertical: 12, marginVertical: -14 },
  todayRow: { flexDirection: 'row', gap: 16 },
  todayCol: { flex: 1, gap: 2 },
  vr: { width: 1, backgroundColor: colors.border },
  monthLine: { borderTopWidth: 1, borderTopColor: colors.border, paddingTop: 10 },
  carbonRow: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    minHeight: 44,
    marginBottom: -8,
    borderTopWidth: 1,
    borderTopColor: colors.border,
  },
  inline: { flexDirection: 'row', alignItems: 'center', gap: 6 },
});
