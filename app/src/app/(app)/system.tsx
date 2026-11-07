// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// System status: the health of each part of the backend. Where the readings
// come from (demo data or the Pi) is not shown in the app.
import { StyleSheet, Text, View } from 'react-native';

import { Screen } from '@/components/Screen';
import { Card, Label, Pill, Row, StatusLine, text } from '@/components/ui';
import { ago, clock } from '@/services/format';
import { useSystemStatus } from '@/services/status';
import { colors, fonts } from '@/theme';

function when(iso: string | null, prefix: string): string {
  if (!iso) return 'never';
  return `${prefix} ${clock(new Date(iso))}`;
}

// The route is /system because the Expo dev server owns /status.
export default function SystemStatus() {
  const status = useSystemStatus();
  const s = status.data;

  return (
    <Screen title="System status" subtitle="Backend health" back={{ href: '/', label: 'Home' }}>
      <Card style={{ gap: 0, paddingBottom: 8 }}>
        <View style={[styles.between, { paddingBottom: 6 }]}>
          <Label>System</Label>
          {s ? <Pill tone={s.ok ? 'good' : 'warn'}>{s.ok ? 'All OK' : 'Check'}</Pill> : null}
        </View>
        {s ? (
          <>
            <Row first minHeight={36} label="Backend" right={<Text style={styles.mono}>v{s.version}</Text>} />
            <Row minHeight={36} label="Database" right={<Text style={styles.mono}>SQLite · {s.database_ok ? 'OK' : 'error'}</Text>} />
            <Row
              minHeight={36}
              label="Last reading"
              right={
                <Text style={styles.mono}>
                  {s.last_reading_age_s == null ? 'none yet' : ago(0, s.last_reading_age_s * 1000)}
                </Text>
              }
            />
            <Row
              minHeight={36}
              label="Octopus rates"
              right={
                <Text style={styles.mono}>
                  {s.tariff.source === 'manual' && !s.tariff.fetched_at ? 'manual rates' : when(s.tariff.fetched_at, s.tariff.stale ? 'stale,' : 'cached')}
                </Text>
              }
            />
            <Row
              minHeight={36}
              label="Carbon intensity"
              right={<Text style={styles.mono}>{when(s.carbon.fetched_at, s.carbon.stale ? 'stale,' : 'updated')}</Text>}
            />
            <Row
              minHeight={36}
              label="Alert engine"
              right={
                <Text style={styles.mono}>
                  {s.alerts.rules_on} rules on{s.alerts.active ? ` · ${s.alerts.active} active` : ''}
                </Text>
              }
            />
            <Row
              minHeight={36}
              label="Metering chip"
              right={<Text style={styles.mono}>{s.source.metering_chip_connected ? 'connected' : 'not connected'}</Text>}
            />
          </>
        ) : (
          <Text style={text.small}>{status.isError ? 'Could not load the status' : 'Loading…'}</Text>
        )}
        {s?.source.last_error ? <StatusLine tone="bad">{s.source.last_error}</StatusLine> : null}
      </Card>
    </Screen>
  );
}

const styles = StyleSheet.create({
  between: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' },
  mono: { fontFamily: fonts.mono, fontSize: 13, color: colors.text },
});
