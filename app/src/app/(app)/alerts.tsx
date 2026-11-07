// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Alerts (design: "Alerts"): the active alert with Acknowledge, earlier
// alerts and a link to the rules.
import { useMutation } from '@tanstack/react-query';
import { useRouter } from 'expo-router';
import { useEffect, useState } from 'react';
import { Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';

import { Icon } from '@/components/Icon';
import { Screen } from '@/components/Screen';
import { Button, Card, Dot, Label, Pill, text } from '@/components/ui';
import { formatLimit, formatRuleValue, RULES, useInvalidateAlerts } from '@/services/alerts';
import { useApi, useAuth, useAuthedQuery } from '@/services/auth';
import { clock, duration, weekday } from '@/services/format';
import { useLive } from '@/services/LiveProvider';
import { useNow } from '@/services/useNow';
import { z } from 'zod';

import { type Alert, alertListSchema, okSchema, ruleListSchema } from '@/services/schemas';
import { colors, fonts } from '@/theme';

function ActiveCard({ alert, current, now, onAck, acking }: { alert: Alert; current?: number; now: number; onAck: () => void; acking: boolean }) {
  const router = useRouter();
  const rule = RULES[alert.rule];
  const raised = Date.parse(alert.raised_at);
  const [value, unit] = formatRuleValue(alert.rule, current ?? alert.value).split(' ');
  return (
    <Card tone="danger" style={{ gap: 10 }}>
      <View style={styles.between}>
        <Label>Active now</Label>
        <Pill tone="danger">{rule.name}</Pill>
      </View>
      <View style={styles.valueRow}>
        <Text style={styles.big}>{value}</Text>
        <Text style={styles.bigUnit}>{unit}</Text>
      </View>
      <Text style={styles.explain}>
        Over the {formatLimit(alert.rule, alert.threshold)} limit for {duration(now - raised)}. Started {clock(new Date(raised))}. It
        clears when it stays under {formatLimit(alert.rule, alert.clear_level)}.
      </Text>
      <View style={{ flexDirection: 'row', gap: 10 }}>
        <Button
          style={{ flex: 1 }}
          variant="danger"
          title={alert.acknowledged_at ? 'Acknowledged' : 'Acknowledge'}
          disabled={!!alert.acknowledged_at}
          loading={acking}
          onPress={onAck}
        />
        <Button
          style={{ flex: 1, borderColor: colors.dangerBorder }}
          variant="secondary"
          title={rule.see.label}
          onPress={() => router.navigate(rule.see.href)}
        />
      </View>
    </Card>
  );
}

export default function Alerts() {
  const router = useRouter();
  const api = useApi();
  const now = useNow(15_000);
  const { snapshot, lastAlert } = useLive();
  const invalidate = useInvalidateAlerts();
  const alerts = useAuthedQuery({
    queryKey: ['alerts', 'all'],
    queryFn: () => api.get('/alerts?state=all&limit=50', alertListSchema),
  });
  const rules = useAuthedQuery({ queryKey: ['alert-rules'], queryFn: () => api.get('/settings/alerts', ruleListSchema) });
  const rulesOn = rules.data?.filter((r) => r.enabled).length;
  const ack = useMutation({
    mutationFn: (id: number) => api.post(`/alerts/${id}/ack`, okSchema),
    onSuccess: () => invalidate(),
  });
  const { user } = useAuth();
  const isAdmin = user?.role === 'admin';
  // Two taps: "Clear", then "Tap again to clear".
  const [confirmClear, setConfirmClear] = useState(false);
  const clear = useMutation({
    mutationFn: () => api.delete('/alerts/history', z.object({ ok: z.literal(true), deleted: z.number() })),
    onSuccess: () => {
      setConfirmClear(false);
      void invalidate();
    },
  });

  // A pushed alert refreshes the list straight away.
  useEffect(() => {
    if (lastAlert) void invalidate();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [lastAlert]);

  const list = alerts.data ?? [];
  // Acknowledged alerts leave "Active now" and join the history list (they
  // stay on the dashboard until they clear).
  const active = list.filter((a) => a.active && !a.acknowledged_at);
  const weekAgo = now - 7 * 86_400_000;
  const earlier = list.filter((a) => (a.active && a.acknowledged_at) || (!a.active && Date.parse(a.raised_at) > weekAgo));
  const live = (a: Alert) =>
    a.rule === 'high_power'
      ? snapshot?.power?.active_w
      : a.rule === 'high_temperature'
        ? snapshot?.env?.temperature_c
        : snapshot?.env?.humidity_pct;

  return (
    <Screen title="Alerts" subtitle={active.length ? `${active.length} to acknowledge · pushed live` : 'Pushed live'}>
      {active.map((a) => (
        <ActiveCard
          key={a.id}
          alert={a}
          current={live(a)}
          now={now}
          acking={ack.isPending && ack.variables === a.id}
          onAck={() => ack.mutate(a.id)}
        />
      ))}

      <Card style={{ gap: 0, paddingTop: 12, paddingBottom: 4 }}>
        <View style={styles.historyHead}>
          <Label>Acknowledged and earlier this week</Label>
          {isAdmin && earlier.length > 0 ? (
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={confirmClear ? 'Tap again to clear the alert history' : 'Clear the alert history'}
              disabled={clear.isPending}
              onPress={() => (confirmClear ? clear.mutate() : setConfirmClear(true))}
              style={[styles.clear, confirmClear && styles.clearConfirm]}
            >
              <Text style={[styles.clearText, confirmClear && { color: colors.onDanger }]}>
                {clear.isPending ? 'Clearing…' : confirmClear ? 'Tap again to clear' : 'Clear'}
              </Text>
            </Pressable>
          ) : null}
        </View>
        {earlier.length === 0 ? (
          <Text style={[text.small, { paddingVertical: 14 }]}>No alerts in the last 7 days.</Text>
        ) : (
          // Its own scroll area, so a long history does not push the rules link away.
          <ScrollView style={styles.history} nestedScrollEnabled>
          {earlier.map((a, i) => {
            const raised = new Date(a.raised_at);
            const lasted = (a.cleared_at ? Date.parse(a.cleared_at) : now) - raised.getTime();
            return (
              <View key={a.id} style={[styles.item, i > 0 && styles.divider]}>
                <Dot color={RULES[a.rule].color} />
                <View style={{ flex: 1, gap: 2 }}>
                  <Text style={styles.itemTitle}>
                    {RULES[a.rule].name} · {formatRuleValue(a.rule, a.peak_value)}
                  </Text>
                  <Text style={text.small}>
                    {a.active ? 'Acknowledged · not cleared yet · over ' : 'Over '}
                    {formatLimit(a.rule, a.threshold)} for {duration(lasted)}
                  </Text>
                </View>
                <Text style={text.small}>
                  {weekday(raised)} {clock(raised)}
                </Text>
              </View>
            );
          })}
          </ScrollView>
        )}
        {clear.isError ? <Text style={[text.error, { paddingVertical: 6 }]}>Could not clear the history</Text> : null}
      </Card>

      <Pressable accessibilityRole="link" onPress={() => router.navigate('/alert-rules')} style={styles.rulesLink}>
        <Text style={[text.body, { fontSize: 15 }]}>Alert rules</Text>
        <View style={styles.inline}>
          <Text style={text.muted13}>{rulesOn !== undefined ? `${rulesOn} rules on` : ''}</Text>
          <Icon name="chevronRight" size={18} color={colors.muted} />
        </View>
      </Pressable>
    </Screen>
  );
}

const styles = StyleSheet.create({
  between: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' },
  valueRow: { flexDirection: 'row', alignItems: 'baseline', gap: 6 },
  big: { fontFamily: fonts.monoMedium, fontSize: 36, color: colors.danger },
  bigUnit: { fontFamily: fonts.sans, fontSize: 16, color: colors.dangerMuted },
  explain: { fontFamily: fonts.sans, fontSize: 13, lineHeight: 19, color: colors.dangerMuted },
  item: { flexDirection: 'row', alignItems: 'center', gap: 12, minHeight: 60 },
  divider: { borderTopWidth: 1, borderTopColor: colors.border },
  historyHead: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 8, minHeight: 32 },
  history: { maxHeight: 360 },
  clear: {
    minHeight: 32,
    paddingHorizontal: 12,
    justifyContent: 'center',
    borderRadius: 10,
    borderWidth: 1,
    borderColor: colors.dangerBorder,
  },
  clearConfirm: { backgroundColor: colors.danger, borderColor: colors.danger },
  clearText: { fontFamily: fonts.sansSemiBold, fontSize: 13, color: colors.danger },
  rulesLink: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    minHeight: 52,
    paddingHorizontal: 16,
    backgroundColor: colors.card,
    borderWidth: 1,
    borderColor: colors.border,
    borderRadius: 20,
  },
  inline: { flexDirection: 'row', alignItems: 'center', gap: 6 },
  itemTitle: { fontFamily: fonts.sansMedium, fontSize: 14, color: colors.text },
});
