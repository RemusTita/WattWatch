// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Signed-in area: one live WebSocket for every screen, and tabs with the
// custom tab bar. Detail screens are tab routes too, so the bar stays
// visible on them as in the design.
import { Tabs } from 'expo-router/js-tabs';

import { TabBar } from '@/components/TabBar';
import { LiveProvider } from '@/services/LiveProvider';
import { colors } from '@/theme';

const DETAIL_SCREENS = ['alerts', 'alert-rules', 'carbon', 'tariff', 'invite', 'system', 'account'] as const;

export default function AppLayout() {
  return (
    <LiveProvider>
      <Tabs
        backBehavior="history"
        tabBar={(props) => <TabBar {...props} />}
        screenOptions={{ headerShown: false, sceneStyle: { backgroundColor: colors.bg } }}
      >
        <Tabs.Screen name="index" />
        <Tabs.Screen name="power" />
        <Tabs.Screen name="energy" />
        <Tabs.Screen name="climate" />
        {/* Detail screens: not in the tab bar, but declared so deep links and
            browser refreshes resolve to them. */}
        {DETAIL_SCREENS.map((name) => (
          <Tabs.Screen key={name} name={name} />
        ))}
      </Tabs>
    </LiveProvider>
  );
}
