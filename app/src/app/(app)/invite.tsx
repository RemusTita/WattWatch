// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Invite someone (design: "Invite"): role and expiry, the new code shown once
// with Copy, and open invites with Revoke. Admins only.
import { useMutation, useQueryClient } from '@tanstack/react-query';
import * as Clipboard from 'expo-clipboard';
import { useState } from 'react';
import { StyleSheet, Text, View } from 'react-native';

import { errorMessage } from '@/components/forms';
import { Screen } from '@/components/Screen';
import { Button, Card, Label, Segmented, StatusLine, text } from '@/components/ui';
import { useApi, useAuth, useAuthedQuery } from '@/services/auth';
import { type CreatedInvite, createdInviteSchema, inviteListSchema, okSchema } from '@/services/schemas';
import { colors, fonts } from '@/theme';

const EXPIRY = [
  { value: '24', label: '24 hours' },
  { value: '168', label: '7 days' },
] as const;

/** "6 d left", "5 h left" */
function timeLeft(expiresAt: string, now = Date.now()): string {
  const h = Math.max(0, (Date.parse(expiresAt) - now) / 3_600_000);
  return h >= 24 ? `${Math.floor(h / 24)} d left` : `${Math.max(1, Math.floor(h))} h left`;
}

export default function Invite() {
  const api = useApi();
  const qc = useQueryClient();
  const { user } = useAuth();
  const [hours, setHours] = useState<'24' | '168'>('24');
  const [created, setCreated] = useState<CreatedInvite | null>(null);
  const [copied, setCopied] = useState(false);
  const isAdmin = user?.role === 'admin';
  const open = useAuthedQuery({
    queryKey: ['invites'],
    queryFn: () => api.get('/invites', inviteListSchema),
    enabled: isAdmin,
  });
  const create = useMutation({
    mutationFn: () => api.post('/invites', createdInviteSchema, { role: 'viewer', expires_in_hours: Number(hours) }),
    onSuccess: (invite) => {
      setCreated(invite);
      setCopied(false);
      void qc.invalidateQueries({ queryKey: ['invites'] });
    },
  });
  const revoke = useMutation({
    mutationFn: (id: number) => api.delete(`/invites/${id}`, okSchema),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['invites'] }),
  });

  if (!isAdmin) {
    return (
      <Screen title="Invite someone" subtitle="Admins only" back={{ href: '/', label: 'Home' }}>
        <Card>
          <Text style={text.body}>Only admins can invite people.</Text>
        </Card>
      </Screen>
    );
  }

  return (
    <Screen title="Invite someone" subtitle="Admins only" back={{ href: '/', label: 'Home' }}>
      <Card style={{ gap: 10 }}>
        <Text style={text.small}>
          The code creates a viewer account: they see the data but cannot change settings or invite anyone.
        </Text>
        <Label>Expires in</Label>
        <Segmented label="Expiry" options={EXPIRY} value={hours} onChange={setHours} />
        <Button big title="Create invite code" loading={create.isPending} onPress={() => create.mutate()} />
        {create.isError ? <StatusLine tone="bad">{errorMessage(create.error)}</StatusLine> : null}
      </Card>

      {created ? (
        <Card tone="good" style={{ gap: 6 }}>
          <Label color={colors.goodTitle}>New code</Label>
          <Text selectable style={styles.code}>
            {created.code}
          </Text>
          <Text style={[text.small, { color: colors.goodText }]}>
            {created.role === 'admin' ? 'Admin' : 'Viewer'} · single use · expires in {hours === '24' ? '24 h' : '7 days'}. Shown
            once, so share it now.
          </Text>
          <Button
            variant="light"
            style={{ marginTop: 4 }}
            title={copied ? 'Copied' : 'Copy code'}
            onPress={async () => {
              await Clipboard.setStringAsync(created.code);
              setCopied(true);
            }}
          />
        </Card>
      ) : null}

      <Card style={{ gap: 0, paddingTop: 12, paddingBottom: 4 }}>
        <Label>Open invites</Label>
        {(open.data ?? []).length === 0 ? (
          <Text style={[text.small, { paddingVertical: 14 }]}>No open invites.</Text>
        ) : (
          (open.data ?? []).map((inv, i) => (
            <View key={inv.id} style={[styles.invite, i > 0 && styles.divider]}>
              <View style={{ flex: 1, gap: 2 }}>
                <Text style={styles.hint}>{inv.hint}-····</Text>
                <Text style={text.small}>
                  {inv.role === 'admin' ? 'Admin' : 'Viewer'} · {timeLeft(inv.expires_at)}
                </Text>
              </View>
              <Button
                variant="dangerOutline"
                title="Revoke"
                accessibilityLabel={`Revoke ${inv.hint}`}
                loading={revoke.isPending && revoke.variables === inv.id}
                onPress={() => revoke.mutate(inv.id)}
              />
            </View>
          ))
        )}
      </Card>
    </Screen>
  );
}

const styles = StyleSheet.create({
  code: { fontFamily: fonts.monoMedium, fontSize: 22, letterSpacing: 0.8, color: colors.text },
  invite: { flexDirection: 'row', alignItems: 'center', gap: 12, minHeight: 56 },
  divider: { borderTopWidth: 1, borderTopColor: colors.border },
  hint: { fontFamily: fonts.mono, fontSize: 14, color: colors.text },
});
