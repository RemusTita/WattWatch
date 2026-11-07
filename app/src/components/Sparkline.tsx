// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Minimal line chart for the dashboard (hand-built SVG, works on native and web).
import { useState } from 'react';
import { View } from 'react-native';
import Svg, { Circle, Polyline } from 'react-native-svg';

/** Maps values to "x,y" points inside width x height with a little padding. */
function sparkPoints(values: number[], width: number, height: number, pad = 4): string {
  if (values.length === 0 || width <= 0) return '';
  const min = Math.min(...values);
  const max = Math.max(...values);
  const span = max - min || 1;
  const step = values.length > 1 ? width / (values.length - 1) : 0;
  return values
    .map((v, i) => {
      const x = values.length > 1 ? i * step : width;
      const y = max === min ? height / 2 : pad + (1 - (v - min) / span) * (height - 2 * pad);
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(' ');
}

export function Sparkline({
  values,
  color,
  height = 44,
  label,
}: {
  values: number[];
  color: string;
  height?: number;
  label: string;
}) {
  const [width, setWidth] = useState(0);
  const inner = Math.max(0, width - 4);
  const points = sparkPoints(values, inner, height);
  const last = points.split(' ').pop()?.split(',').map(Number);
  return (
    <View
      accessible
      accessibilityRole="image"
      accessibilityLabel={label}
      style={{ height }}
      onLayout={(e) => setWidth(e.nativeEvent.layout.width)}
    >
      {width > 0 && values.length > 0 ? (
        <Svg width={width} height={height}>
          <Polyline
            points={points}
            fill="none"
            stroke={color}
            strokeWidth={2}
            strokeLinecap="round"
            strokeLinejoin="round"
          />
          {last && last.length === 2 ? <Circle cx={last[0]} cy={last[1]} r={3.5} fill={color} /> : null}
        </Svg>
      ) : null}
    </View>
  );
}
