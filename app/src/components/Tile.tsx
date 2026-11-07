// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
import { Children, cloneElement, isValidElement, type ReactElement, type ReactNode } from 'react';
import { StyleSheet, Text, View } from 'react-native';

import { Dot, Value } from './ui';
import { colors, fonts, radius } from '@/theme';

/** Small reading tile: coloured dot, label, value and unit. */
export function Tile({
  label,
  value,
  unit,
  dot,
  basis,
}: {
  label: string;
  value: string;
  unit: string;
  dot: string;
  basis?: `${number}%`;
}) {
  return (
    <View style={[styles.tile, basis && { flexBasis: basis }]} accessible accessibilityLabel={`${label} ${value} ${unit}`}>
      <View style={styles.head}>
        <Dot color={dot} />
        <Text style={styles.label}>{label}</Text>
      </View>
      <Value value={value} unit={unit} size={basis === '28%' ? 22 : 26} unitSize={14} />
    </View>
  );
}

/** Two columns by default; `columns={3}` for a row of small tiles. */
export function TileGrid({ children, columns = 2 }: { children: ReactNode; columns?: 2 | 3 }) {
  const basis = columns === 3 ? '28%' : '40%';
  return (
    <View style={styles.grid}>
      {Children.map(children, (child) =>
        isValidElement(child) ? cloneElement(child as ReactElement<{ basis?: string }>, { basis }) : child,
      )}
    </View>
  );
}

const styles = StyleSheet.create({
  grid: { flexDirection: 'row', flexWrap: 'wrap', gap: 12 },
  tile: {
    flexGrow: 1,
    flexBasis: '40%',
    backgroundColor: colors.card,
    borderWidth: 1,
    borderColor: colors.border,
    borderRadius: radius.tile,
    paddingHorizontal: 14,
    paddingVertical: 12,
    gap: 6,
  },
  head: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  label: { fontFamily: fonts.sans, fontSize: 13, color: colors.muted },
});
