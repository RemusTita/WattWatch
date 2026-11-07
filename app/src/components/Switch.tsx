// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// On/off switch drawn like the design (amber track, dark knob).
import { Pressable, View } from 'react-native';

import { colors } from '@/theme';

export function Switch({
  value,
  onChange,
  label,
  disabled,
}: {
  value: boolean;
  onChange: (v: boolean) => void;
  label: string;
  disabled?: boolean;
}) {
  return (
    <Pressable
      accessibilityRole="switch"
      accessibilityLabel={label}
      accessibilityState={{ checked: value, disabled }}
      disabled={disabled}
      onPress={() => onChange(!value)}
      style={{
        width: 52,
        height: 32,
        borderRadius: 16,
        backgroundColor: value ? colors.accent : colors.raisedBorder,
        opacity: disabled ? 0.6 : 1,
      }}
    >
      <View
        style={{
          position: 'absolute',
          top: 4,
          left: value ? 24 : 4,
          width: 24,
          height: 24,
          borderRadius: 12,
          backgroundColor: value ? colors.onAccent : colors.text,
        }}
      />
    </Pressable>
  );
}
