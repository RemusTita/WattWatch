// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Small building blocks shared by every screen, styled after the design preview.
import type { ReactNode } from 'react';
import {
  ActivityIndicator,
  Pressable,
  type StyleProp,
  StyleSheet,
  Text,
  TextInput,
  type TextInputProps,
  type TextStyle,
  View,
  type ViewStyle,
} from 'react-native';

import { colors, fonts, radius } from '@/theme';

export function Card({
  children,
  style,
  tone = 'default',
}: {
  children: ReactNode;
  style?: StyleProp<ViewStyle>;
  tone?: 'default' | 'danger' | 'good';
}) {
  const toneStyle =
    tone === 'danger'
      ? { backgroundColor: colors.dangerBg, borderColor: colors.dangerBorder }
      : tone === 'good'
        ? { backgroundColor: colors.goodBg, borderColor: colors.goodBorder }
        : null;
  return <View style={[styles.card, toneStyle, style]}>{children}</View>;
}

export function Label({ children, color = colors.muted }: { children: ReactNode; color?: string }) {
  return <Text style={[styles.label, { color }]}>{children}</Text>;
}

export function Dot({ color, size = 8 }: { color: string; size?: number }) {
  return <View style={{ width: size, height: size, borderRadius: size / 2, backgroundColor: color }} />;
}

const pillTones = {
  good: { fg: colors.good, bg: colors.goodBg },
  warn: { fg: colors.accent, bg: colors.estimateBg },
  danger: { fg: colors.danger, bg: colors.dangerChip },
  muted: { fg: colors.muted, bg: colors.raised },
} as const;

export type PillTone = keyof typeof pillTones;

export function Pill({ tone, children, dot = true }: { tone: PillTone; children: ReactNode; dot?: boolean }) {
  const t = pillTones[tone];
  return (
    <View style={[styles.pill, { backgroundColor: t.bg }]}>
      {dot ? <Dot color={t.fg} size={6} /> : null}
      <Text style={[styles.pillText, { color: t.fg }]}>{children}</Text>
    </View>
  );
}

/** The small "Estimate" tag. */
export function EstimateTag({ children = 'Estimate' }: { children?: ReactNode }) {
  return <Text style={styles.estimate}>{children}</Text>;
}

type ButtonVariant = 'primary' | 'secondary' | 'danger' | 'dangerOutline' | 'light';

export function Button({
  title,
  onPress,
  variant = 'primary',
  disabled,
  loading,
  style,
  big,
  accessibilityLabel,
}: {
  title: string;
  onPress?: () => void;
  variant?: ButtonVariant;
  disabled?: boolean;
  loading?: boolean;
  style?: StyleProp<ViewStyle>;
  big?: boolean;
  accessibilityLabel?: string;
}) {
  const v = buttonVariants[variant];
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={accessibilityLabel ?? title}
      accessibilityState={{ disabled: !!disabled || !!loading, busy: !!loading }}
      disabled={disabled || loading}
      onPress={onPress}
      style={({ pressed }) => [
        styles.button,
        big && styles.buttonBig,
        v.box,
        (disabled || loading) && { opacity: 0.5 },
        pressed && { opacity: 0.85 },
        style,
      ]}
    >
      {loading ? (
        <ActivityIndicator color={v.text.color} />
      ) : (
        <Text style={[styles.buttonText, big && styles.buttonTextBig, v.text]}>{title}</Text>
      )}
    </Pressable>
  );
}

const buttonVariants: Record<ButtonVariant, { box: ViewStyle; text: TextStyle }> = {
  primary: { box: { backgroundColor: colors.accent }, text: { color: colors.onAccent, fontFamily: fonts.sansSemiBold } },
  secondary: {
    box: { backgroundColor: colors.raised, borderWidth: 1, borderColor: colors.raisedBorder },
    text: { color: colors.text, fontFamily: fonts.sansMedium },
  },
  danger: { box: { backgroundColor: colors.danger }, text: { color: colors.onDanger, fontFamily: fonts.sansSemiBold } },
  dangerOutline: {
    box: { borderWidth: 1, borderColor: colors.dangerBorder },
    text: { color: colors.danger, fontFamily: fonts.sansSemiBold },
  },
  light: { box: { backgroundColor: colors.text }, text: { color: colors.bg, fontFamily: fonts.sansSemiBold } },
};

export function Segmented<T extends string>({
  options,
  value,
  onChange,
  label,
}: {
  options: readonly { value: T; label: string }[];
  value: T;
  onChange: (v: T) => void;
  label: string;
}) {
  return (
    <View accessibilityRole="radiogroup" accessibilityLabel={label} style={styles.segmented}>
      {options.map((o) => {
        const on = o.value === value;
        return (
          <Pressable
            key={o.value}
            accessibilityRole="radio"
            accessibilityState={{ selected: on, checked: on }}
            onPress={() => onChange(o.value)}
            style={[styles.segment, on && { backgroundColor: colors.accent }]}
          >
            <Text style={[styles.segmentText, on && styles.segmentTextOn]}>{o.label}</Text>
          </Pressable>
        );
      })}
    </View>
  );
}

export function Field({
  label,
  hint,
  mono,
  ...input
}: TextInputProps & { label: string; hint?: string; mono?: boolean }) {
  return (
    <View style={styles.field}>
      <Text style={styles.fieldLabel}>{label}</Text>
      <TextInput
        accessibilityLabel={label}
        placeholderTextColor={colors.muted}
        autoCapitalize="none"
        autoCorrect={false}
        {...input}
        style={[styles.input, mono && { fontFamily: fonts.mono, fontSize: 15 }]}
      />
      {hint ? <Text style={styles.fieldHint}>{hint}</Text> : null}
    </View>
  );
}

/** A coloured dot and a short line, for connection and code status. */
export function StatusLine({ tone, children }: { tone: 'good' | 'bad' | 'muted'; children: ReactNode }) {
  const color = tone === 'good' ? colors.good : tone === 'bad' ? colors.danger : colors.muted;
  return (
    <View style={styles.statusLine}>
      <Dot color={color} size={6} />
      <Text style={[styles.statusText, { color }]}>{children}</Text>
    </View>
  );
}

/** Big number with a unit, in IBM Plex Mono. */
export function Value({
  value,
  unit,
  size = 26,
  color = colors.text,
  unitSize,
}: {
  value: string;
  unit?: string;
  size?: number;
  color?: string;
  unitSize?: number;
}) {
  return (
    <View style={styles.valueRow}>
      <Text style={[styles.value, { fontSize: size, color }]}>{value}</Text>
      {unit ? (
        <Text style={[styles.unit, { fontSize: unitSize ?? Math.max(12, Math.round(size * 0.54)) }]}>{unit}</Text>
      ) : null}
    </View>
  );
}

/** Label on the left, value on the right, with a divider above (except the first). */
export function Row({
  label,
  value,
  first,
  bold,
  minHeight = 44,
  mono = true,
  right,
}: {
  label: ReactNode;
  value?: string;
  first?: boolean;
  bold?: boolean;
  minHeight?: number;
  mono?: boolean;
  right?: ReactNode;
}) {
  return (
    <View style={[styles.row, { minHeight }, !first && styles.rowDivider]}>
      {typeof label === 'string' ? (
        <Text style={[styles.rowLabel, bold && styles.rowLabelBold]}>{label}</Text>
      ) : (
        label
      )}
      {right ?? (
        <Text style={[mono ? styles.rowValueMono : styles.rowValue, bold && { fontSize: 16 }]}>{value}</Text>
      )}
    </View>
  );
}

export const text = StyleSheet.create({
  body: { fontFamily: fonts.sans, fontSize: 14, color: colors.text },
  small: { fontFamily: fonts.sans, fontSize: 12, color: colors.muted, lineHeight: 17 },
  muted13: { fontFamily: fonts.sans, fontSize: 13, color: colors.muted },
  link: { fontFamily: fonts.sansMedium, fontSize: 14, color: colors.accent },
  error: { fontFamily: fonts.sans, fontSize: 13, color: colors.danger },
});

const styles = StyleSheet.create({
  card: {
    backgroundColor: colors.card,
    borderWidth: 1,
    borderColor: colors.border,
    borderRadius: radius.card,
    paddingHorizontal: 16,
    paddingVertical: 14,
    gap: 10,
  },
  label: {
    fontFamily: fonts.sansMedium,
    fontSize: 12,
    letterSpacing: 0.72,
    textTransform: 'uppercase',
  },
  pill: {
    flexDirection: 'row',
    alignItems: 'center',
    alignSelf: 'flex-start',
    gap: 6,
    borderRadius: radius.pill,
    paddingHorizontal: 10,
    paddingVertical: 4,
  },
  pillText: { fontFamily: fonts.sansSemiBold, fontSize: 12 },
  estimate: {
    fontFamily: fonts.sansSemiBold,
    fontSize: 11,
    color: colors.accent,
    backgroundColor: colors.estimateBg,
    borderRadius: radius.pill,
    paddingHorizontal: 8,
    paddingVertical: 2,
    overflow: 'hidden',
  },
  button: {
    minHeight: 44,
    borderRadius: radius.control,
    alignItems: 'center',
    justifyContent: 'center',
    paddingHorizontal: 16,
  },
  buttonBig: { height: 52, borderRadius: radius.button },
  buttonText: { fontSize: 14 },
  buttonTextBig: { fontSize: 16 },
  segmented: {
    flexDirection: 'row',
    gap: 4,
    padding: 4,
    backgroundColor: colors.card,
    borderWidth: 1,
    borderColor: colors.border,
    borderRadius: radius.button,
  },
  segment: { flex: 1, height: 44, borderRadius: 10, alignItems: 'center', justifyContent: 'center' },
  segmentText: { fontFamily: fonts.sansMedium, fontSize: 14, color: colors.muted },
  segmentTextOn: { fontFamily: fonts.sansSemiBold, color: colors.onAccent },
  field: { gap: 6 },
  fieldLabel: { fontFamily: fonts.sansMedium, fontSize: 13, color: colors.muted },
  fieldHint: { fontFamily: fonts.sans, fontSize: 12, color: colors.muted },
  input: {
    height: 48,
    paddingHorizontal: 14,
    backgroundColor: colors.bg,
    borderWidth: 1,
    borderColor: colors.border,
    borderRadius: radius.control,
    color: colors.text,
    fontFamily: fonts.sans,
    fontSize: 16,
  },
  statusLine: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  statusText: { fontFamily: fonts.sans, fontSize: 12, flexShrink: 1 },
  valueRow: { flexDirection: 'row', alignItems: 'baseline', gap: 4 },
  value: { fontFamily: fonts.monoMedium, letterSpacing: -0.3 },
  unit: { fontFamily: fonts.sans, color: colors.muted },
  row: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 12 },
  rowDivider: { borderTopWidth: 1, borderTopColor: colors.border },
  rowLabel: { fontFamily: fonts.sans, fontSize: 14, color: colors.muted, flexShrink: 1 },
  rowLabelBold: { fontFamily: fonts.sansSemiBold, color: colors.text },
  rowValue: { fontFamily: fonts.sans, fontSize: 14, color: colors.text },
  rowValueMono: { fontFamily: fonts.mono, fontSize: 15, color: colors.text },
});
