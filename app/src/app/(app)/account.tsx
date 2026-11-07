// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Account and password: who is signed in, change password, sign out.
import { useState } from 'react';
import { Platform, StyleSheet, Text, View } from 'react-native';

import { capitalise, initial } from '@/components/AccountMenu';
import { errorMessage } from '@/components/forms';
import { Screen } from '@/components/Screen';
import { Button, Card, Field, Label, StatusLine, text } from '@/components/ui';
import { daysLeft, useAuth } from '@/services/auth';
import { okSchema } from '@/services/schemas';
import { session } from '@/services/session';
import { colors, fonts } from '@/theme';

function DeleteAccount() {
  const { api } = useAuth();
  const [password, setPassword] = useState('');
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const remove = async () => {
    setBusy(true);
    setError(null);
    try {
      await api.request('/auth/account', okSchema, { method: 'DELETE', body: { password } });
      // The session no longer exists; return to sign-in.
      session.onUnauthorized();
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  };

  return (
    <Card style={{ gap: 12 }}>
      <Label>Delete account</Label>
      <Text style={text.small}>
        Deletes your account and signs you out everywhere. Readings for the home are not affected. This cannot be undone.
      </Text>
      {confirming ? (
        <>
          <Field label="Password" value={password} onChangeText={setPassword} secureTextEntry autoComplete="current-password" />
          {error ? <StatusLine tone="bad">{error}</StatusLine> : null}
          <View style={{ flexDirection: 'row', gap: 10 }}>
            <Button style={{ flex: 1 }} variant="secondary" title="Cancel" onPress={() => setConfirming(false)} />
            <Button
              style={{ flex: 1 }}
              variant="danger"
              title="Delete for good"
              disabled={!password}
              loading={busy}
              onPress={remove}
            />
          </View>
        </>
      ) : (
        <Button variant="dangerOutline" title="Delete my account" onPress={() => setConfirming(true)} />
      )}
    </Card>
  );
}

export default function Account() {
  const { user, api, signOut } = useAuth();
  const [current, setCurrent] = useState('');
  const [next, setNext] = useState('');
  const [confirm, setConfirm] = useState('');
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<{ ok: boolean; message: string } | null>(null);
  if (!user) return null;
  const isAdmin = user.role === 'admin';

  const mismatch = confirm.length > 0 && confirm !== next;
  const change = async () => {
    setBusy(true);
    setResult(null);
    try {
      await api.post('/auth/password', okSchema, { current_password: current, new_password: next });
      setCurrent('');
      setNext('');
      setConfirm('');
      setResult({ ok: true, message: 'Password changed. Other devices were signed out.' });
    } catch (e) {
      setResult({ ok: false, message: errorMessage(e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <Screen title="Account and password" subtitle="Signed in user" back={{ href: '/', label: 'Home' }}>
      <Card style={{ padding: 16, gap: 14 }}>
        <View style={styles.who}>
          <View style={styles.avatar}>
            <Text style={styles.avatarText}>{initial(user.username)}</Text>
          </View>
          <View style={{ gap: 2 }}>
            <Text style={styles.name}>{capitalise(user.username)}</Text>
            <Text style={text.muted13}>
              {capitalise(user.role)} · signed in on this {Platform.OS === 'web' ? 'device' : 'phone'}
            </Text>
            <Text style={text.small}>Session expires in {daysLeft(user.session_expires_at)} days</Text>
          </View>
        </View>
        <Button title="Sign out" variant="dangerOutline" onPress={() => void signOut()} />
      </Card>

      <Card style={{ gap: 14 }}>
        <Label>Change password</Label>
        <Field label="Current password" value={current} onChangeText={setCurrent} secureTextEntry autoComplete="current-password" />
        <Field
          label="New password"
          value={next}
          onChangeText={setNext}
          secureTextEntry
          autoComplete="new-password"
          hint="At least 12 characters"
        />
        <Field label="Confirm new password" value={confirm} onChangeText={setConfirm} secureTextEntry autoComplete="new-password" />
        {mismatch ? <StatusLine tone="bad">The passwords do not match</StatusLine> : null}
        {result ? <StatusLine tone={result.ok ? 'good' : 'bad'}>{result.message}</StatusLine> : null}
        <Button
          big
          title="Change password"
          onPress={change}
          loading={busy}
          disabled={!current || next.length < 12 || next !== confirm}
        />
      </Card>
      {isAdmin ? (
        <Text style={[text.small, { paddingHorizontal: 4 }]}>
          The admin account cannot be deleted from the app, because the home needs one admin.
        </Text>
      ) : (
        <DeleteAccount />
      )}
    </Screen>
  );
}

const styles = StyleSheet.create({
  who: { flexDirection: 'row', alignItems: 'center', gap: 14 },
  avatar: { width: 52, height: 52, borderRadius: 26, backgroundColor: colors.accent, alignItems: 'center', justifyContent: 'center' },
  avatarText: { fontFamily: fonts.sansSemiBold, fontSize: 22, color: colors.onAccent },
  name: { fontFamily: fonts.sansSemiBold, fontSize: 18, color: colors.text },
});
