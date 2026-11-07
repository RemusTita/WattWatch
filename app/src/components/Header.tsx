// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Screen header: optional back button, title and subtitle on the left; the
// alert bell and the avatar (account menu) on the right.
import { type Href, useRouter } from 'expo-router';
import { useState } from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';

import { AccountMenu, capitalise, initial } from './AccountMenu';
import { Icon } from './Icon';
import { useAuth } from '@/services/auth';
import { unacknowledged } from '@/services/alerts';
import { useOptionalLive } from '@/services/LiveProvider';
import { colors, fonts } from '@/theme';

export type HeaderProps = {
  title: string;
  subtitle?: string;
  back?: { href: Href; label: string };
  /** Active alerts; defaults to the live count. The bell turns red with a badge above zero. */
  alertCount?: number;
};

export function Header({ title, subtitle, back, alertCount: count }: HeaderProps) {
  const router = useRouter();
  const { user } = useAuth();
  const live = useOptionalLive();
  // Acknowledged alerts stay on the Alerts screen but no longer count here.
  const alertCount = count ?? (live ? unacknowledged(live.activeAlerts).length : 0);
  const [menuOpen, setMenuOpen] = useState(false);
  const alerting = alertCount > 0;

  return (
    <View style={styles.header}>
      <View style={styles.left}>
        {back ? (
          <Pressable
            accessibilityRole="link"
            accessibilityLabel={router.canGoBack() ? 'Back' : `Back to ${back.label}`}
            onPress={() => (router.canGoBack() ? router.back() : router.navigate(back.href))}
            style={styles.back}
          >
            <Icon name="chevronLeft" size={22} color={colors.text} />
          </Pressable>
        ) : null}
        <View style={{ gap: 2, flexShrink: 1 }}>
          <Text accessibilityRole="header" style={styles.title} numberOfLines={1}>
            {title}
          </Text>
          {subtitle ? (
            <Text style={styles.subtitle} numberOfLines={1}>
              {subtitle}
            </Text>
          ) : null}
        </View>
      </View>
      <View style={styles.right}>
        <Pressable
          accessibilityRole="link"
          accessibilityLabel={alerting ? `Alerts, ${alertCount} active` : 'Alerts'}
          onPress={() => router.navigate('/alerts')}
          style={styles.circle}
        >
          <Icon name="bell" size={20} color={alerting ? colors.danger : colors.text} />
          {alerting ? (
            <View style={styles.badge}>
              <Text style={styles.badgeText}>{alertCount}</Text>
            </View>
          ) : null}
        </Pressable>
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={`Account menu for ${capitalise(user?.username ?? '')}`}
          accessibilityState={{ expanded: menuOpen }}
          onPress={() => setMenuOpen((o) => !o)}
          style={[styles.circle, menuOpen && { borderWidth: 2, borderColor: colors.accent }]}
        >
          <Text style={styles.avatarText}>{initial(user?.username)}</Text>
        </Pressable>
      </View>
      <AccountMenu open={menuOpen} onClose={() => setMenuOpen(false)} />
    </View>
  );
}

const styles = StyleSheet.create({
  header: {
    height: 64,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    paddingLeft: 20,
    paddingRight: 16,
  },
  left: { flexDirection: 'row', alignItems: 'center', gap: 2, flexShrink: 1 },
  back: { width: 44, height: 44, marginLeft: -14, alignItems: 'center', justifyContent: 'center' },
  title: { fontFamily: fonts.sansSemiBold, fontSize: 20, letterSpacing: -0.2, color: colors.text },
  subtitle: { fontFamily: fonts.sans, fontSize: 12, color: colors.muted },
  right: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  circle: {
    width: 44,
    height: 44,
    borderRadius: 22,
    backgroundColor: colors.raised,
    borderWidth: 1,
    borderColor: colors.raisedBorder,
    alignItems: 'center',
    justifyContent: 'center',
  },
  avatarText: { fontFamily: fonts.sansSemiBold, fontSize: 16, color: colors.text },
  badge: {
    position: 'absolute',
    top: -3,
    right: -3,
    minWidth: 18,
    height: 18,
    paddingHorizontal: 5,
    borderRadius: 9,
    backgroundColor: colors.danger,
    alignItems: 'center',
    justifyContent: 'center',
  },
  badgeText: { fontFamily: fonts.sansSemiBold, fontSize: 11, color: colors.onDanger },
});
