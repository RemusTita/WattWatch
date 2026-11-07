// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Tariff and costs (design: "Tariff"): the Octopus plan, rates, how today is
// costed, when the rates were fetched (with Refresh) and, for admins, the
// plan and region picker.
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { StyleSheet, Text, View } from 'react-native';

import { Chips } from '@/components/Chips';
import { errorMessage } from '@/components/forms';
import { Screen } from '@/components/Screen';
import { Button, Card, Field, Label, Pill, Row, Segmented, StatusLine, text, Value } from '@/components/ui';
import { useApi, useAuth, useAuthedQuery } from '@/services/auth';
import { pence, useTariff } from '@/services/energy';
import { clock, fixed, gbp } from '@/services/format';
import { useLive } from '@/services/LiveProvider';
import { productListSchema, type Tariff, tariffSchema, type TariffSettings, tariffSettingsSchema } from '@/services/schemas';
import { colors, fonts, radius } from '@/theme';

/** "Fetched 06:00 today" / "Fetched 18:00 on 6 Nov" */
function fetchedText(iso: string | null, now = new Date()): string {
  if (!iso) return 'Never fetched';
  const d = new Date(iso);
  const sameDay = d.toDateString() === now.toDateString();
  return sameDay ? `Fetched ${clock(d)} today` : `Fetched ${clock(d)} on ${d.getDate()} ${d.toLocaleString('en-GB', { month: 'short' })}`;
}

function sourcePill(t: Tariff) {
  if (t.source === 'manual') return <Pill tone="muted">Manual rates</Pill>;
  return t.stale ? <Pill tone="warn">Stale, cached</Pill> : <Pill tone="good">Rates cached</Pill>;
}

function PlanEditor({ settings, onSaved }: { settings: TariffSettings; onSaved: () => void }) {
  const api = useApi();
  const [draft, setDraft] = useState(settings);
  const [unit, setUnit] = useState(String(settings.manual_unit_rate_p));
  const [standing, setStanding] = useState(String(settings.manual_standing_charge_p));
  const products = useAuthedQuery({
    queryKey: ['tariff-products'],
    queryFn: () => api.get('/tariff/products', productListSchema),
    enabled: draft.mode === 'octopus',
    staleTime: 6 * 3_600_000,
  });
  const save = useMutation({
    mutationFn: () =>
      api.put('/settings/tariff', tariffSettingsSchema, {
        mode: draft.mode,
        product_code: draft.product_code,
        region: draft.region,
        manual_unit_rate_p: Number(unit),
        manual_standing_charge_p: Number(standing),
      }),
    onSuccess: onSaved,
  });
  const region = draft.regions.find((r) => r.letter === draft.region);

  return (
    <Card style={{ gap: 12 }}>
      <Label>Change plan</Label>
      <Segmented
        label="Rates from"
        options={[
          { value: 'octopus', label: 'Octopus' },
          { value: 'manual', label: 'Manual' },
        ]}
        value={draft.mode}
        onChange={(mode) => setDraft({ ...draft, mode })}
      />
      {draft.mode === 'octopus' ? (
        <>
          <Text style={text.muted13}>Product</Text>
          {products.data ? (
            <Chips
              label="Product"
              options={products.data.map((p) => ({ value: p.code, label: p.display_name }))}
              value={draft.product_code}
              onChange={(product_code) => setDraft({ ...draft, product_code })}
            />
          ) : (
            <Text style={text.small}>{products.isError ? 'Octopus could not be reached; the product list needs internet.' : 'Loading products…'}</Text>
          )}
          <Text style={text.muted13}>Region · {region ? `${region.letter} · ${region.name}` : draft.region}</Text>
          <Chips
            label="Region"
            options={draft.regions.map((r) => ({ value: r.letter, label: r.letter }))}
            value={draft.region}
            onChange={(r) => setDraft({ ...draft, region: r })}
          />
        </>
      ) : (
        <>
          <Field label="Unit rate (pence per kWh, inc VAT)" value={unit} onChangeText={setUnit} keyboardType="decimal-pad" />
          <Field label="Standing charge (pence per day, inc VAT)" value={standing} onChangeText={setStanding} keyboardType="decimal-pad" />
        </>
      )}
      {save.isError ? <StatusLine tone="bad">{errorMessage(save.error)}</StatusLine> : null}
      {save.isSuccess ? <StatusLine tone="good">Saved. New rates are being fetched.</StatusLine> : null}
      <Button big title="Save plan" loading={save.isPending} onPress={() => save.mutate()} />
    </Card>
  );
}

export default function TariffScreen() {
  const api = useApi();
  const qc = useQueryClient();
  const { user } = useAuth();
  const { snapshot } = useLive();
  const tariff = useTariff();
  const isAdmin = user?.role === 'admin';
  const settings = useAuthedQuery({
    queryKey: ['tariff-settings'],
    queryFn: () => api.get('/settings/tariff', tariffSettingsSchema),
  });
  const refresh = useMutation({
    mutationFn: () => api.post('/tariff/refresh', tariffSchema),
    onSuccess: (t) => qc.setQueryData(['tariff'], t),
  });
  const t = tariff.data;
  const today = snapshot?.today;
  const usage = today?.usage_cost_gbp;
  const standing = t ? t.standing_charge_p / 100 : undefined;
  const kwh = today?.energy_kwh;
  const avgRate = usage != null && kwh ? (usage * 100) / kwh : t?.unit_rate_p;
  const agile = (t?.unit_rates_today.length ?? 0) > 1;

  return (
    <Screen title="Tariff and costs" subtitle="Octopus Energy public rates" back={{ href: '/', label: 'Home' }}>
      {t ? (
        <>
          <Card style={{ gap: 0, paddingBottom: 6 }}>
            <View style={[styles.between, { paddingBottom: 6 }]}>
              <Label>{t.source === 'octopus' ? 'Octopus Energy plan' : 'Tariff'}</Label>
              {sourcePill(t)}
            </View>
            {t.source === 'octopus' ? (
              <>
                <Row first minHeight={36} label="Product" right={<Text style={styles.mono}>{t.product_name}</Text>} />
                <Row minHeight={36} label="Region" right={<Text style={styles.mono}>{t.region} · {t.region_name}</Text>} />
                <Row minHeight={36} label="Tariff code" right={<Text style={styles.mono}>{t.tariff_code}</Text>} />
                <Row
                  minHeight={36}
                  label="Rates valid from"
                  right={
                    <Text style={styles.mono}>
                      {t.rates_valid_from ? new Date(t.rates_valid_from).toLocaleDateString('en-GB', { day: 'numeric', month: 'short', year: 'numeric' }) : '–'}
                    </Text>
                  }
                />
              </>
            ) : (
              <Text style={[text.small, { paddingBottom: 8 }]}>
                Manual rates are in use{t.last_error ? ' because Octopus could not be reached' : ''}.
              </Text>
            )}
          </Card>

          <View style={styles.tiles}>
            <View style={styles.tile}>
              <Text style={text.muted13}>Unit rate{agile ? ' now' : ''}</Text>
              <Value value={fixed(t.unit_rate_p, 1)} unit="p per kWh" size={26} unitSize={14} color={colors.accent} />
              <Text style={text.small}>including VAT</Text>
            </View>
            <View style={styles.tile}>
              <Text style={text.muted13}>Standing charge</Text>
              <Value value={fixed(t.standing_charge_p, 1)} unit="p per day" size={26} unitSize={14} />
              <Text style={text.small}>including VAT</Text>
            </View>
          </View>
          {agile ? (
            <Text style={[text.small, { paddingHorizontal: 4 }]}>
              Half-hourly prices today: {fixed(Math.min(...t.unit_rates_today.map((r) => r.pence)), 1)}p to{' '}
              {fixed(Math.max(...t.unit_rates_today.map((r) => r.pence)), 1)}p per kWh.
            </Text>
          ) : null}

          <Card style={{ gap: 0, paddingVertical: 6 }}>
            <Row
              first
              label={`Today · ${kwh != null ? fixed(kwh, 2) : '–'} kWh × ${avgRate != null ? pence(avgRate) : '–'}`}
              value={usage != null ? gbp(usage) : '–'}
            />
            <Row label="Standing charge · 1 day" value={standing != null ? gbp(standing) : '–'} />
            <Row bold label="Today so far" value={usage != null && standing != null ? gbp(usage + standing) : '–'} />
          </Card>

          <Card style={styles.source}>
            <View style={{ gap: 2, flexShrink: 1 }}>
              <Text style={text.body}>{fetchedText(t.fetched_at)}</Text>
              <Text style={text.small}>Octopus public tariff API, no key needed</Text>
            </View>
            <Button variant="secondary" title="Refresh" loading={refresh.isPending} onPress={() => refresh.mutate()} />
          </Card>
          {refresh.isError ? <StatusLine tone="bad">{errorMessage(refresh.error)}</StatusLine> : null}
          {t.stale && t.last_error ? <StatusLine tone="bad">Last refresh failed: {t.last_error}</StatusLine> : null}
        </>
      ) : (
        <Text style={text.small}>{tariff.isError ? 'Could not load the tariff' : 'Loading…'}</Text>
      )}

      <Text style={[text.small, { paddingHorizontal: 4 }]}>
        Only admins can change the plan and region. If Octopus cannot be reached, the last cached rates are used and marked stale.
      </Text>
      {isAdmin && settings.data ? (
        <PlanEditor
          key={JSON.stringify(settings.data)}
          settings={settings.data}
          onSaved={() => {
            void qc.invalidateQueries({ queryKey: ['tariff-settings'] });
            // The backend refreshes in the background; pick up the new rates shortly.
            setTimeout(() => void qc.invalidateQueries({ queryKey: ['tariff'] }), 1500);
          }}
        />
      ) : null}
    </Screen>
  );
}

const styles = StyleSheet.create({
  between: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' },
  mono: { fontFamily: fonts.mono, fontSize: 13, color: colors.text, flexShrink: 1, textAlign: 'right' },
  tiles: { flexDirection: 'row', gap: 12 },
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
  source: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 12, paddingVertical: 12 },
});
