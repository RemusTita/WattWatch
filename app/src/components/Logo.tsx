// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
import { View } from 'react-native';

import { Icon } from './Icon';
import { colors } from '@/theme';

/** Amber rounded square with the lightning bolt. */
export function Logo({ size = 60 }: { size?: number }) {
  return (
    <View
      style={{
        width: size,
        height: size,
        borderRadius: size * 0.3,
        backgroundColor: colors.accent,
        alignItems: 'center',
        justifyContent: 'center',
      }}
    >
      <Icon name="bolt" size={size / 2} color={colors.onAccent} />
    </View>
  );
}
