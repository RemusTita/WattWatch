// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Sign in (design: "Main").
import { Link } from 'expo-router';
import { useState } from 'react';
import { KeyboardAvoidingView, Platform, ScrollView, StyleSheet, Text, View } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';

import { authStyles, Checkbox, errorMessage } from '@/components/forms';
import { Logo } from '@/components/Logo';
import { ServerStatus } from '@/components/ServerStatus';
import { Button, Field, text } from '@/components/ui';
import { useAuth } from '@/services/auth';
import { displayServer } from '@/services/config';
import { useServerCheck } from '@/services/useServerCheck';
import { colors, fonts } from '@/theme';

export default function SignIn() {
  const { serverUrl, setServerUrl, signIn } = useAuth();
  const [server, setServer] = useState(displayServer(serverUrl));
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [remember, setRemember] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const check = useServerCheck(serverUrl);

  const submit = async () => {
    setError(null);
    setBusy(true);
    try {
      await signIn(username, password, remember);
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  };

  return (
    <SafeAreaView style={styles.root}>
      <KeyboardAvoidingView style={{ flex: 1 }} behavior={Platform.OS === 'ios' ? 'padding' : undefined}>
        <ScrollView contentContainerStyle={styles.scroll} keyboardShouldPersistTaps="handled">
          <View style={styles.brand}>
            <Logo />
            <Text style={styles.h1}>WattWatch</Text>
            <Text style={styles.lead}>Sign in to your home energy monitor</Text>
          </View>

          <View style={styles.form}>
            <Field
              label="Server"
              mono
              value={server}
              onChangeText={(v) => {
                setServer(v);
                setServerUrl(v);
              }}
              keyboardType="url"
            />
            <View style={{ marginTop: -8 }}>
              <ServerStatus check={check} />
            </View>
            <Field label="Username" value={username} onChangeText={setUsername} autoComplete="username" textContentType="username" />
            <Field
              label="Password"
              value={password}
              onChangeText={setPassword}
              secureTextEntry
              autoComplete="current-password"
              textContentType="password"
              onSubmitEditing={submit}
            />
            <Checkbox
              checked={remember}
              onChange={setRemember}
              label={Platform.OS === 'web' ? 'Keep me signed in on this device' : 'Keep me signed in on this phone'}
            />
            {error ? <Text accessibilityRole="alert" style={text.error}>{error}</Text> : null}
            <Button big title="Sign in" onPress={submit} loading={busy} disabled={!username || !password} />
          </View>

          <Link href="/register" style={styles.register}>
            New here? Create an account with a code
          </Link>

          <Text style={styles.footer}>
            Your readings stay on your home network.{'\n'}Viewers can see data; admins can change tariff and alert rules.
          </Text>
        </ScrollView>
      </KeyboardAvoidingView>
    </SafeAreaView>
  );
}

const styles = StyleSheet.create({
  ...authStyles,
  footer: { fontFamily: fonts.sans, fontSize: 12, lineHeight: 18, color: colors.muted, textAlign: 'center' },
});
