// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Page frame: header plus a scrolling column with the design's 16 px gutters.
import type { ReactNode } from 'react';
import { RefreshControl, ScrollView, StyleSheet, View } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';

import { Header, type HeaderProps } from './Header';
import { colors } from '@/theme';

export function Screen({
  children,
  refreshing,
  onRefresh,
  ...header
}: HeaderProps & { children: ReactNode; refreshing?: boolean; onRefresh?: () => void }) {
  return (
    <SafeAreaView edges={['top']} style={styles.root}>
      <Header {...header} />
      <ScrollView
        style={styles.scroll}
        contentContainerStyle={styles.content}
        refreshControl={
          onRefresh ? (
            <RefreshControl refreshing={!!refreshing} onRefresh={onRefresh} tintColor={colors.muted} />
          ) : undefined
        }
      >
        <View style={styles.inner}>{children}</View>
      </ScrollView>
    </SafeAreaView>
  );
}

const styles = StyleSheet.create({
  root: { flex: 1, backgroundColor: colors.bg },
  scroll: { flex: 1 },
  content: { paddingHorizontal: 16, paddingTop: 4, paddingBottom: 16 },
  inner: { gap: 12 },
});
