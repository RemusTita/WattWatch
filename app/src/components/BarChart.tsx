// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Rounded bar chart with values above the bars, styled after the design's
// "Energy per day" chart. The last bar (now) is highlighted.
import { useState } from 'react';
import { View } from 'react-native';
import Svg, { G, Line, Rect, Text as SvgText } from 'react-native-svg';

import { colors } from '@/theme';

export type Bar = { label: string; value: number; valueLabel?: string };

const MONO = 'IBMPlexMono_400Regular';
const SANS = 'IBMPlexSans_400Regular';
const SANS_BOLD = 'IBMPlexSans_600SemiBold';

export function BarChart({
  bars,
  height = 168,
  label,
  showValues = true,
  labelEvery = 1,
}: {
  bars: Bar[];
  height?: number;
  label: string;
  showValues?: boolean;
  /** Show every n-th x label (dense charts). */
  labelEvery?: number;
}) {
  const [width, setWidth] = useState(0);
  const base = height - 28;
  const top = showValues ? 18 : 4;
  const max = Math.max(...bars.map((b) => b.value), 0.0001);
  const slot = bars.length ? width / bars.length : 0;
  const barW = Math.max(2, Math.min(30, slot * 0.65));

  return (
    <View
      accessible
      accessibilityRole="image"
      accessibilityLabel={label}
      style={{ height }}
      onLayout={(e) => setWidth(e.nativeEvent.layout.width)}
    >
      {width > 0 ? (
        <Svg width={width} height={height}>
          <Line x1={0} x2={width} y1={base} y2={base} stroke={colors.border} strokeWidth={1} />
          {bars.map((b, i) => {
            const h = (b.value / max) * (base - top);
            const x = i * slot + (slot - barW) / 2;
            const last = i === bars.length - 1;
            const showLabel = last || i % labelEvery === 0;
            return (
              <G key={`${b.label}-${i}`}>
                <Rect x={x} y={base - h} width={barW} height={Math.max(h, 0.5)} rx={Math.min(5, barW / 3)} fill={last ? colors.accent : colors.accentDim} />
                {showValues ? (
                  <SvgText x={x + barW / 2} y={base - h - 5} textAnchor="middle" fontFamily={MONO} fontSize={11} fill={last ? colors.text : colors.muted}>
                    {b.valueLabel ?? b.value.toFixed(1)}
                  </SvgText>
                ) : null}
                {showLabel ? (
                  <SvgText
                    x={x + barW / 2}
                    y={height - 10}
                    textAnchor="middle"
                    fontFamily={last ? SANS_BOLD : SANS}
                    fontSize={12}
                    fill={last ? colors.accent : colors.muted}
                  >
                    {b.label}
                  </SvgText>
                ) : null}
              </G>
            );
          })}
        </Svg>
      ) : null}
    </View>
  );
}
