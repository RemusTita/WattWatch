// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// − value + control with 44 px targets, as in the design's alert rules.
import { Pressable, StyleSheet, Text, View } from 'react-native';

import { colors, fonts } from '@/theme';

export function Stepper({
  label,
  value,
  unit,
  onDecrease,
  onIncrease,
  disabled,
}: {
  label: string;
  value: string;
  unit: string;
  onDecrease: () => void;
  onIncrease: () => void;
  disabled?: boolean;
}) {
  return (
    <View style={styles.row}>
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={`Decrease ${label}`}
        disabled={disabled}
        onPress={onDecrease}
        style={[styles.button, disabled && styles.off]}
      >
        <Text style={styles.sign}>−</Text>
      </Pressable>
      <Text style={styles.value} accessibilityLabel={`${label} ${value} ${unit}`}>
        {value} <Text style={styles.unit}>{unit}</Text>
      </Text>
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={`Increase ${label}`}
        disabled={disabled}
        onPress={onIncrease}
        style={[styles.button, disabled && styles.off]}
      >
        <Text style={styles.sign}>+</Text>
      </Pressable>
    </View>
  );
}

const styles = StyleSheet.create({
  row: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  button: {
    width: 44,
    height: 44,
    borderRadius: 12,
    borderWidth: 1,
    borderColor: colors.raisedBorder,
    backgroundColor: colors.raised,
    alignItems: 'center',
    justifyContent: 'center',
  },
  off: { opacity: 0.4 },
  sign: { fontFamily: fonts.sans, fontSize: 20, color: colors.text },
  value: { fontFamily: fonts.mono, fontSize: 15, minWidth: 76, textAlign: 'center', color: colors.text },
  unit: { fontFamily: fonts.mono, fontSize: 12, color: colors.muted },
});
