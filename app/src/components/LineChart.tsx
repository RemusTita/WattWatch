// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Hand-built SVG line/area chart (react-native-svg), styled after the design's
// power chart: dashed grid lines, mono axis labels, a dot at the latest value.
import { useState } from 'react';
import { View } from 'react-native';
import Svg, { Circle, Line, Polygon, Polyline, Text as SvgText } from 'react-native-svg';

import type { Series } from '@/services/history';
import { colors } from '@/theme';

export type ChartProps = {
  data: Series;
  from: number;
  to: number;
  color: string;
  height: number;
  label: string;
  /** Fill under the line. */
  area?: boolean;
  /** Y range; defaults to the data range with some padding. */
  yMin?: number;
  yMax?: number;
  /** Labelled horizontal grid values (shown with a left gutter). */
  yTicks?: { value: number; label: string }[];
  /** Labels under the x axis, spread evenly from `from` to `to`. */
  xLabels?: string[];
};

const MONO = 'IBMPlexMono_400Regular';

export function LineChart({ data, from, to, color, height, label, area, yMin, yMax, yTicks, xLabels }: ChartProps) {
  const [width, setWidth] = useState(0);
  const gutter = yTicks ? 40 : 0;
  const bottom = xLabels ? 24 : 0;
  const top = yTicks ? 10 : 4;
  const plotH = height - bottom - top;
  const plotW = Math.max(1, width - gutter - 4);

  const values = data.map((d) => d.v);
  const lo = yMin ?? (values.length ? Math.min(...values) : 0);
  const hiRaw = yMax ?? (values.length ? Math.max(...values) : 1);
  const pad = yMin === undefined && yMax === undefined ? (hiRaw - lo) * 0.15 || 1 : 0;
  const y0 = lo - pad;
  const y1 = hiRaw + pad;
  const span = to - from || 1;

  const x = (t: number) => gutter + ((t - from) / span) * plotW;
  const y = (v: number) => top + (1 - (v - y0) / (y1 - y0 || 1)) * plotH;
  const pts = data.map((d) => `${x(d.t).toFixed(1)},${y(d.v).toFixed(1)}`).join(' ');
  const last = data[data.length - 1];
  const baseY = top + plotH;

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
          {yTicks?.map((tick, i) => (
            <Line
              key={tick.value}
              x1={gutter}
              x2={width}
              y1={y(tick.value)}
              y2={y(tick.value)}
              stroke={colors.border}
              strokeWidth={1}
              strokeDasharray={i === 0 ? undefined : '3 4'}
            />
          ))}
          {yTicks?.map((tick) => (
            <SvgText key={`l${tick.value}`} x={gutter - 8} y={y(tick.value) + 3} textAnchor="end" fontFamily={MONO} fontSize={11} fill={colors.muted}>
              {tick.label}
            </SvgText>
          ))}
          {area && data.length > 1 ? (
            <Polygon
              points={`${pts} ${x(last.t).toFixed(1)},${baseY} ${x(data[0].t).toFixed(1)},${baseY}`}
              fill={color}
              fillOpacity={0.14}
            />
          ) : null}
          {data.length > 1 ? (
            <Polyline points={pts} fill="none" stroke={color} strokeWidth={2} strokeLinejoin="round" strokeLinecap="round" />
          ) : null}
          {last ? <Circle cx={x(last.t)} cy={y(last.v)} r={3.5} fill={color} /> : null}
          {xLabels?.map((text, i) => {
            const n = xLabels.length - 1;
            const xi = gutter + (n ? (i / n) * plotW : 0);
            const anchor = i === 0 ? 'start' : i === n ? 'end' : 'middle';
            return (
              <SvgText key={`${text}${i}`} x={xi} y={height - 5} textAnchor={anchor} fontFamily={MONO} fontSize={11} fill={colors.muted}>
                {text}
              </SvgText>
            );
          })}
        </Svg>
      ) : null}
    </View>
  );
}
