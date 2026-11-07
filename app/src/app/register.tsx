// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Create an account with a setup or invite code (design: "Register").
import { Link } from 'expo-router';
import { useEffect, useState } from 'react';
import { KeyboardAvoidingView, Platform, ScrollView, StyleSheet, Text, View } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';

import { authStyles, errorMessage } from '@/components/forms';
import { Logo } from '@/components/Logo';
import { ServerStatus } from '@/components/ServerStatus';
import { Button, Field, StatusLine, text } from '@/components/ui';
import { useAuth } from '@/services/auth';
import { looksComplete, roleSentence } from '@/services/codes';
import { displayServer } from '@/services/config';
import { type CodeInfo, codeInfoSchema, sessionSchema } from '@/services/schemas';
import { useServerCheck } from '@/services/useServerCheck';
import { colors, fonts } from '@/theme';

type CodeState = { code: string; info: CodeInfo | null; error: string | null };

export default function Register() {
  const { api, serverUrl, acceptSession } = useAuth();
  const check = useServerCheck(serverUrl);
  const [code, setCode] = useState('');
  const [codeState, setCodeState] = useState<CodeState | null>(null);
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [confirm, setConfirm] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Ask the server what the code gives, once the whole code is typed.
  useEffect(() => {
    if (!looksComplete(code)) return;
    let cancelled = false;
    const timer = setTimeout(() => {
      api
        .post('/auth/code', codeInfoSchema, { code })
        .then((info) => !cancelled && setCodeState({ code, info, error: null }))
        .catch((e) => !cancelled && setCodeState({ code, info: null, error: errorMessage(e) }));
    }, 400);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [api, code]);

  const current = codeState?.code === code ? codeState : null;
  const mismatch = confirm.length > 0 && confirm !== password;
  const tooShort = password.length > 0 && password.length < 12;

  const submit = async () => {
    setError(null);
    setBusy(true);
    try {
      const session = await api.post('/auth/register', sessionSchema, { code, username: username.trim(), password });
      await acceptSession(session, true);
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  };

  return (
    <SafeAreaView style={authStyles.root}>
      <KeyboardAvoidingView style={{ flex: 1 }} behavior={Platform.OS === 'ios' ? 'padding' : undefined}>
        <ScrollView contentContainerStyle={[authStyles.scroll, { gap: 20 }]} keyboardShouldPersistTaps="handled">
          <View style={[authStyles.brand, { gap: 8 }]}>
            <Logo size={48} />
            <Text style={styles.h1}>Create your account</Text>
            <Text style={[authStyles.lead, { fontSize: 14 }]}>
              Use the setup code printed by the server on first start, or an invite code from an admin.
            </Text>
          </View>

          <View style={[authStyles.form, { gap: 14 }]}>
            <ServerStatus check={check} prefix={displayServer(serverUrl)} />
            <Field label="Registration code" mono value={code} onChangeText={setCode} autoCapitalize="characters" />
            {current?.info ? (
              <View style={{ marginTop: -6 }}>
                <StatusLine tone="good">{roleSentence(current.info.kind, current.info.role)}</StatusLine>
              </View>
            ) : current?.error ? (
              <View style={{ marginTop: -6 }}>
                <StatusLine tone="bad">{current.error}</StatusLine>
              </View>
            ) : null}
            <Field label="Username" value={username} onChangeText={setUsername} autoComplete="username" />
            <Field
              label="Password"
              value={password}
              onChangeText={setPassword}
              secureTextEntry
              autoComplete="new-password"
              hint="At least 12 characters"
            />
            <Field label="Confirm password" value={confirm} onChangeText={setConfirm} secureTextEntry autoComplete="new-password" />
            {mismatch ? <StatusLine tone="bad">The passwords do not match</StatusLine> : null}
            {error ? (
              <Text accessibilityRole="alert" style={text.error}>
                {error}
              </Text>
            ) : null}
            <Button
              big
              title="Create account"
              onPress={submit}
              loading={busy}
              disabled={!code || !username || tooShort || !password || password !== confirm}
            />
          </View>

          <Link href="/sign-in" style={[authStyles.register, { marginTop: 0, fontFamily: fonts.sans }]}>
            Already have an account? Sign in
          </Link>
        </ScrollView>
      </KeyboardAvoidingView>
    </SafeAreaView>
  );
}

const styles = StyleSheet.create({
  h1: { fontFamily: fonts.sansSemiBold, fontSize: 26, letterSpacing: -0.5, color: colors.text, textAlign: 'center' },
});
