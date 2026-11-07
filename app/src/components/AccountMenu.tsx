// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// The account menu that drops down from the avatar button (design: "Account menu").
import { type Href, useRouter } from 'expo-router';
import { Modal, Pressable, StyleSheet, Text, useWindowDimensions, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { daysLeft, useAuth } from '@/services/auth';
import { displayServer } from '@/services/config';
import { colors, fonts } from '@/theme';

type Item = { label: string; href: Href; adminOnly?: boolean };

// Everything that used to be on the Settings tab lives here. Alerts are
// reached from the bell, and alert rules from the Alerts page.
const ITEMS: Item[] = [
  { label: 'Account and password', href: '/account' },
  { label: 'Tariff and costs', href: '/tariff' },
  { label: 'Grid carbon', href: '/carbon' },
  { label: 'Invite someone', href: '/invite', adminOnly: true },
  { label: 'System status', href: '/system' },
];

export function initial(name: string | undefined): string {
  return (name?.trim()[0] ?? '?').toUpperCase();
}

export function capitalise(s: string): string {
  return s.charAt(0).toUpperCase() + s.slice(1);
}

export function AccountMenu({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { user, serverUrl, signOut } = useAuth();
  const router = useRouter();
  const insets = useSafeAreaInsets();
  const { width } = useWindowDimensions();
  if (!user) return null;
  // Line the menu up with the avatar inside the 480 px app column on wide screens.
  const right = 16 + Math.max(0, (width - 480) / 2);

  const go = (href: Href) => {
    onClose();
    router.navigate(href);
  };

  return (
    <Modal visible={open} transparent animationType="fade" onRequestClose={onClose}>
      <View style={styles.fill}>
        <Pressable accessibilityLabel="Close account menu" style={styles.overlay} onPress={onClose} />
        <View accessibilityRole="menu" accessibilityLabel="Account" style={[styles.menu, { top: insets.top + 64, right }]}>
          <View style={styles.who}>
            <View style={styles.avatar}>
              <Text style={styles.avatarText}>{initial(user.username)}</Text>
            </View>
            <View style={{ gap: 2, flexShrink: 1 }}>
              <Text style={styles.name}>{capitalise(user.username)}</Text>
              <Text style={styles.meta}>
                {capitalise(user.role)} · {displayServer(serverUrl)}
              </Text>
            </View>
          </View>
          <View style={[styles.divider, { marginTop: 0 }]} />
          {ITEMS.filter((i) => !i.adminOnly || user.role === 'admin').map((item) => (
            <Pressable
              key={item.label}
              accessibilityRole="menuitem"
              onPress={() => go(item.href)}
              style={({ pressed }) => [styles.item, pressed && { backgroundColor: colors.card }]}
            >
              <Text style={styles.itemText}>{item.label}</Text>
            </Pressable>
          ))}
          <View style={styles.divider} />
          <Pressable
            accessibilityRole="menuitem"
            onPress={() => {
              onClose();
              void signOut();
            }}
            style={({ pressed }) => [styles.item, pressed && { backgroundColor: colors.card }]}
          >
            <Text style={[styles.itemText, styles.signOut]}>Sign out</Text>
          </Pressable>
          <Text style={styles.expiry}>Session expires in {daysLeft(user.session_expires_at)} days</Text>
        </View>
      </View>
    </Modal>
  );
}

const styles = StyleSheet.create({
  fill: { flex: 1 },
  overlay: { flex: 1, backgroundColor: colors.overlay },
  menu: {
    position: 'absolute',
    width: 288,
    padding: 8,
    gap: 2,
    backgroundColor: colors.raised,
    borderWidth: 1,
    borderColor: colors.raisedBorder,
    borderRadius: 18,
    shadowColor: '#000',
    shadowOpacity: 0.5,
    shadowRadius: 20,
    shadowOffset: { width: 0, height: 16 },
    elevation: 12,
  },
  who: { flexDirection: 'row', alignItems: 'center', gap: 12, paddingHorizontal: 12, paddingTop: 10, paddingBottom: 12 },
  avatar: {
    width: 44,
    height: 44,
    borderRadius: 22,
    backgroundColor: colors.accent,
    alignItems: 'center',
    justifyContent: 'center',
  },
  avatarText: { fontFamily: fonts.sansSemiBold, fontSize: 18, color: colors.onAccent },
  name: { fontFamily: fonts.sansSemiBold, fontSize: 16, color: colors.text },
  meta: { fontFamily: fonts.sans, fontSize: 12, color: colors.muted },
  divider: { height: 1, backgroundColor: colors.border, marginHorizontal: 4, marginVertical: 4 },
  item: { minHeight: 44, justifyContent: 'center', paddingHorizontal: 12, borderRadius: 10 },
  itemText: { fontFamily: fonts.sans, fontSize: 15, color: colors.text },
  signOut: { fontFamily: fonts.sansMedium, color: colors.danger },
  expiry: { fontFamily: fonts.sans, fontSize: 12, color: colors.muted, paddingHorizontal: 12, paddingTop: 4, paddingBottom: 8 },
});
