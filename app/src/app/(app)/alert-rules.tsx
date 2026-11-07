// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Alert rules (design: "AlertSettings"): per rule on/off, threshold and
// duration steppers and the clear level. Only admins can save.
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { StyleSheet, Text, View } from 'react-native';

import { errorMessage } from '@/components/forms';
import { Screen } from '@/components/Screen';
import { Stepper } from '@/components/Stepper';
import { Switch } from '@/components/Switch';
import { Button, Card, Dot, StatusLine, text } from '@/components/ui';
import { RULES } from '@/services/alerts';
import { useApi, useAuth, useAuthedQuery } from '@/services/auth';
import { thousands } from '@/services/format';
import { type Rule, type RuleKind, ruleListSchema } from '@/services/schemas';
import { colors, fonts } from '@/theme';

const STEP: Record<RuleKind, number> = { high_power: 100, high_temperature: 0.5, high_humidity: 1 };
const DURATIONS = [5, 10, 15, 20, 30, 45, 60, 90, 120, 180, 300, 600, 900, 1800, 3600];

/** The clear level the backend will use (threshold minus the rule's margin). */
function clearLevel(rule: RuleKind, threshold: number): number {
  if (rule === 'high_power') return threshold * 0.95;
  if (rule === 'high_temperature') return threshold - 0.5;
  return threshold - 3;
}

function nextDuration(current: number, up: boolean): number {
  if (up) return DURATIONS.find((d) => d > current) ?? DURATIONS[DURATIONS.length - 1];
  return [...DURATIONS].reverse().find((d) => d < current) ?? DURATIONS[0];
}

function show(rule: RuleKind, v: number): string {
  if (rule === 'high_power') return thousands(Math.round(v));
  if (rule === 'high_temperature') return v.toFixed(1);
  return String(Math.round(v));
}

export default function AlertRules() {
  const api = useApi();
  const { user } = useAuth();
  const qc = useQueryClient();
  const isAdmin = user?.role === 'admin';
  const rules = useAuthedQuery({ queryKey: ['alert-rules'], queryFn: () => api.get('/settings/alerts', ruleListSchema) });
  const [draft, setDraft] = useState<Rule[] | null>(null);
  const current = draft ?? rules.data ?? [];
  const save = useMutation({
    mutationFn: (list: Rule[]) =>
      api.put(
        '/settings/alerts',
        ruleListSchema,
        list.map(({ rule, enabled, threshold, duration_s }) => ({ rule, enabled, threshold, duration_s })),
      ),
    onSuccess: (saved) => {
      qc.setQueryData(['alert-rules'], saved);
      setDraft(null);
    },
  });

  const edit = (rule: RuleKind, change: Partial<Rule>) => {
    save.reset();
    setDraft(current.map((r) => (r.rule === rule ? { ...r, ...change } : r)));
  };

  return (
    <Screen
      title="Alert rules"
      subtitle={isAdmin ? 'Admins only · saved on the server' : 'Only admins can change these'}
      back={{ href: '/', label: 'Home' }}
    >
      {current.map((r) => {
        const meta = RULES[r.rule];
        const step = STEP[r.rule];
        const clamp = (v: number) => Math.min(r.max_threshold, Math.max(r.min_threshold, Number(v.toFixed(1))));
        return (
          <Card key={r.rule} style={{ gap: 0, paddingTop: 10, paddingBottom: 8 }}>
            <View style={[styles.row, { minHeight: 44 }]}>
              <View style={styles.inline}>
                <Dot color={meta.color} />
                <Text style={styles.name}>{meta.name}</Text>
              </View>
              <Switch
                value={r.enabled}
                label={`${meta.name} alert ${r.enabled ? 'on' : 'off'}`}
                disabled={!isAdmin}
                onChange={(enabled) => edit(r.rule, { enabled })}
              />
            </View>
            <View style={[styles.row, { minHeight: 56 }]}>
              <Text style={text.muted13}>Alert above</Text>
              <Stepper
                label="Alert above"
                value={show(r.rule, r.threshold)}
                unit={meta.unit}
                disabled={!isAdmin}
                onDecrease={() => edit(r.rule, { threshold: clamp(r.threshold - step) })}
                onIncrease={() => edit(r.rule, { threshold: clamp(r.threshold + step) })}
              />
            </View>
            <View style={[styles.row, styles.divider, { minHeight: 56 }]}>
              <Text style={text.muted13}>For at least</Text>
              <Stepper
                label="For at least"
                value={String(r.duration_s)}
                unit="s"
                disabled={!isAdmin}
                onDecrease={() => edit(r.rule, { duration_s: nextDuration(r.duration_s, false) })}
                onIncrease={() => edit(r.rule, { duration_s: nextDuration(r.duration_s, true) })}
              />
            </View>
            <Text style={[text.small, { paddingTop: 2, paddingBottom: 6 }]}>
              Clears below {show(r.rule, clearLevel(r.rule, r.threshold))} {meta.unit}
            </Text>
          </Card>
        );
      })}
      {rules.isError ? <Text style={text.error}>Could not load the rules</Text> : null}
      {save.isError ? <StatusLine tone="bad">{errorMessage(save.error)}</StatusLine> : null}
      {save.isSuccess ? <StatusLine tone="good">Rules saved</StatusLine> : null}
      {isAdmin ? (
        <Button big title="Save rules" disabled={!draft} loading={save.isPending} onPress={() => draft && save.mutate(draft)} />
      ) : null}
    </Screen>
  );
}

const styles = StyleSheet.create({
  row: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' },
  divider: { borderTopWidth: 1, borderTopColor: colors.border },
  inline: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  name: { fontFamily: fonts.sansSemiBold, fontSize: 15, color: colors.text },
});
