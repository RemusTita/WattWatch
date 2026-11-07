// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Root layout: fonts, React Query, the auth provider and the route guard.
// Signed-out users can only reach sign-in and register; a 401 anywhere flips
// the guard and returns the user to sign-in (Expo Router protected routes,
// https://docs.expo.dev/router/advanced/protected/).
// Import single weights so only these five font files are bundled.
import { IBMPlexMono_400Regular } from '@expo-google-fonts/ibm-plex-mono/400Regular';
import { IBMPlexMono_500Medium } from '@expo-google-fonts/ibm-plex-mono/500Medium';
import { IBMPlexSans_400Regular } from '@expo-google-fonts/ibm-plex-sans/400Regular';
import { IBMPlexSans_500Medium } from '@expo-google-fonts/ibm-plex-sans/500Medium';
import { IBMPlexSans_600SemiBold } from '@expo-google-fonts/ibm-plex-sans/600SemiBold';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { useFonts } from 'expo-font';
import { Stack } from 'expo-router';
import { StatusBar } from 'expo-status-bar';
import { useState } from 'react';
import { ActivityIndicator, Platform, StyleSheet, View } from 'react-native';
import { SafeAreaProvider } from 'react-native-safe-area-context';

import { ApiError } from '@/services/api';
import { AuthProvider, useAuth } from '@/services/auth';
import { colors } from '@/theme';

function makeQueryClient() {
  return new QueryClient({
    defaultOptions: {
      queries: {
        staleTime: 30_000,
        // Do not retry auth or validation failures, only network trouble.
        retry: (count, error) => count < 2 && !(error instanceof ApiError && error.status >= 400),
      },
    },
  });
}

function Routes() {
  const { status } = useAuth();
  // While a saved session is being restored the app area stays reachable, so
  // a deep link (or a browser refresh on /power) is not lost; a splash covers
  // it until we know. A failed restore flips the guard to sign-in.
  const signedIn = status !== 'signedOut';
  return (
    <View style={{ flex: 1 }}>
      <Stack screenOptions={{ headerShown: false, contentStyle: { backgroundColor: colors.bg } }}>
        <Stack.Protected guard={signedIn}>
          <Stack.Screen name="(app)" />
        </Stack.Protected>
        <Stack.Protected guard={!signedIn}>
          <Stack.Screen name="sign-in" />
          <Stack.Screen name="register" />
        </Stack.Protected>
      </Stack>
      {status === 'loading' ? (
        <View style={styles.splash}>
          <ActivityIndicator color={colors.accent} />
        </View>
      ) : null}
    </View>
  );
}

export default function RootLayout() {
  const [queryClient] = useState(makeQueryClient);
  // Fonts are bundled with the app, so they load without internet.
  const [loaded] = useFonts({
    IBMPlexSans_400Regular,
    IBMPlexSans_500Medium,
    IBMPlexSans_600SemiBold,
    IBMPlexMono_400Regular,
    IBMPlexMono_500Medium,
  });

  return (
    <SafeAreaProvider>
      <StatusBar style="light" />
      <View style={styles.page}>
        <View style={styles.column}>
          {loaded ? (
            <QueryClientProvider client={queryClient}>
              <AuthProvider>
                <Routes />
              </AuthProvider>
            </QueryClientProvider>
          ) : null}
        </View>
      </View>
    </SafeAreaProvider>
  );
}

const styles = StyleSheet.create({
  page: { flex: 1, backgroundColor: colors.bg },
  // On a wide browser window the app keeps a phone-width column.
  column: { flex: 1, width: '100%', maxWidth: Platform.OS === 'web' ? 480 : undefined, alignSelf: 'center' },
  splash: {
    position: 'absolute',
    top: 0,
    left: 0,
    right: 0,
    bottom: 0,
    alignItems: 'center',
    justifyContent: 'center',
    backgroundColor: colors.bg,
  },
});
