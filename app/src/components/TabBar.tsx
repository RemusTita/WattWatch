// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Bottom navigation with the design's five tabs. Detail screens (tariff,
// carbon, ...) keep the tab bar visible and highlight their parent tab.
import type { BottomTabBarProps } from 'expo-router/js-tabs';
import { Pressable, StyleSheet, Text, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { Icon, type IconName } from './Icon';
import { colors, fonts } from '@/theme';

const TABS: { route: string; label: string; icon: IconName }[] = [
  { route: 'index', label: 'Home', icon: 'home' },
  { route: 'power', label: 'Power', icon: 'bolt' },
  { route: 'energy', label: 'Energy', icon: 'bars' },
  { route: 'climate', label: 'Climate', icon: 'drop' },
];

/** Which tab a route belongs to. Screens opened from the account menu
 * (account, tariff, alert rules, invite, system status) and Alerts have none. */
const PARENT_TAB: Record<string, string | undefined> = {
  index: 'index',
  power: 'power',
  energy: 'energy',
  carbon: 'energy',
  climate: 'climate',
};

export function TabBar({ state, navigateToTab }: BottomTabBarProps) {
  const insets = useSafeAreaInsets();
  const current = state.routes[state.index]?.name ?? 'index';
  const active = PARENT_TAB[current];

  return (
    <View style={[styles.bar, { paddingBottom: 8 + insets.bottom, height: 72 + insets.bottom }]}>
      <View accessibilityRole="tablist" accessibilityLabel="Main" style={styles.inner}>
        {TABS.map((tab) => {
          const on = tab.route === active;
          const color = on ? colors.accent : colors.muted;
          return (
            <Pressable
              key={tab.route}
              accessibilityRole="tab"
              accessibilityState={{ selected: on }}
              accessibilityLabel={tab.label}
              onPress={() => {
                const key = state.routes.find((r) => r.name === tab.route)?.key;
                if (key) navigateToTab(key);
              }}
              style={styles.tab}
            >
              <Icon name={tab.icon} size={24} color={color} strokeWidth={1.8} />
              <Text style={[styles.label, { color, fontFamily: on ? fonts.sansSemiBold : fonts.sansMedium }]}>
                {tab.label}
              </Text>
            </Pressable>
          );
        })}
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  bar: { backgroundColor: colors.nav, borderTopWidth: 1, borderTopColor: colors.border, paddingHorizontal: 8 },
  inner: { flex: 1, flexDirection: 'row', width: '100%', maxWidth: 480, alignSelf: 'center' },
  tab: { flex: 1, minHeight: 56, alignItems: 'center', justifyContent: 'center', gap: 4 },
  label: { fontSize: 12 },
});
