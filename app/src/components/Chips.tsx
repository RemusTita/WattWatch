// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// A wrapping set of selectable chips (one choice), for longer option lists.
import { Pressable, StyleSheet, Text, View } from 'react-native';

import { colors, fonts } from '@/theme';

export function Chips({
  options,
  value,
  onChange,
  label,
  disabled,
}: {
  options: { value: string; label: string }[];
  value: string;
  onChange: (v: string) => void;
  label: string;
  disabled?: boolean;
}) {
  return (
    <View accessibilityRole="radiogroup" accessibilityLabel={label} style={styles.wrap}>
      {options.map((o) => {
        const on = o.value === value;
        return (
          <Pressable
            key={o.value}
            accessibilityRole="radio"
            accessibilityState={{ checked: on, disabled }}
            disabled={disabled}
            onPress={() => onChange(o.value)}
            style={[styles.chip, on && styles.on]}
          >
            <Text style={[styles.text, on && styles.textOn]}>{o.label}</Text>
          </Pressable>
        );
      })}
    </View>
  );
}

const styles = StyleSheet.create({
  wrap: { flexDirection: 'row', flexWrap: 'wrap', gap: 8 },
  chip: {
    minHeight: 40,
    paddingHorizontal: 12,
    justifyContent: 'center',
    borderRadius: 10,
    borderWidth: 1,
    borderColor: colors.raisedBorder,
    backgroundColor: colors.raised,
  },
  on: { backgroundColor: colors.accent, borderColor: colors.accent },
  text: { fontFamily: fonts.sansMedium, fontSize: 13, color: colors.text },
  textOn: { fontFamily: fonts.sansSemiBold, color: colors.onAccent },
});
