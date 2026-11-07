// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Pieces shared by the sign-in, register and password forms.
import { Pressable, StyleSheet, Text, View } from 'react-native';

import { Icon } from './Icon';
import { text } from './ui';
import { ApiError } from '@/services/api';
import { colors, fonts } from '@/theme';

export function Checkbox({ checked, onChange, label }: { checked: boolean; onChange: (v: boolean) => void; label: string }) {
  return (
    <Pressable
      accessibilityRole="checkbox"
      accessibilityState={{ checked }}
      accessibilityLabel={label}
      onPress={() => onChange(!checked)}
      style={styles.checkRow}
    >
      <View style={[styles.box, checked && styles.boxOn]}>
        {checked ? <Icon name="check" size={14} color={colors.onAccent} strokeWidth={3} /> : null}
      </View>
      <Text style={text.body}>{label}</Text>
    </Pressable>
  );
}

/** A readable message for any error thrown by the API client. */
export function errorMessage(e: unknown): string {
  if (e instanceof ApiError) return e.message;
  return 'Something went wrong';
}

export const authStyles = StyleSheet.create({
  root: { flex: 1, backgroundColor: colors.bg },
  scroll: { flexGrow: 1, justifyContent: 'center', gap: 28, paddingHorizontal: 24, paddingVertical: 24 },
  brand: { alignItems: 'center', gap: 12 },
  h1: { fontFamily: fonts.sansSemiBold, fontSize: 30, letterSpacing: -0.6, color: colors.text, textAlign: 'center' },
  lead: { fontFamily: fonts.sans, fontSize: 15, lineHeight: 21, color: colors.muted, textAlign: 'center' },
  form: {
    gap: 16,
    padding: 20,
    backgroundColor: colors.card,
    borderWidth: 1,
    borderColor: colors.border,
    borderRadius: 20,
  },
  register: {
    alignSelf: 'center',
    paddingVertical: 12,
    marginTop: -12,
    fontFamily: fonts.sansMedium,
    fontSize: 14,
    color: colors.accent,
  },
});

const styles = StyleSheet.create({
  checkRow: { flexDirection: 'row', alignItems: 'center', gap: 10, minHeight: 44 },
  box: {
    width: 20,
    height: 20,
    borderRadius: 4,
    borderWidth: 1.5,
    borderColor: colors.raisedBorder,
    alignItems: 'center',
    justifyContent: 'center',
  },
  boxOn: { backgroundColor: colors.accent, borderColor: colors.accent },
});
