// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Stroke icons drawn with react-native-svg, using the paths from the design preview.
import Svg, { Path } from 'react-native-svg';

const iconPaths = {
  bell: ['M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9M13.73 21a2 2 0 0 1-3.46 0'],
  bolt: ['M13 3L5 14h6l-1 7 8-11h-6z'],
  home: ['M4 11l8-7 8 7v9a1 1 0 0 1-1 1h-5v-6h-4v6H5a1 1 0 0 1-1-1z'],
  bars: ['M5 20V11M12 20V4M19 20v-6'],
  drop: ['M12 3c3 4 6 7 6 11a6 6 0 0 1-12 0c0-4 3-7 6-11z'],
  chevronRight: ['M9 6l6 6-6 6'],
  chevronLeft: ['M15 6l-6 6 6 6'],
  check: ['M5 12l5 5 9-10'],
} as const;

export type IconName = keyof typeof iconPaths;

export function Icon({
  name,
  size = 24,
  color,
  strokeWidth = 2,
}: {
  name: IconName;
  size?: number;
  color: string;
  strokeWidth?: number;
}) {
  return (
    <Svg width={size} height={size} viewBox="0 0 24 24" fill="none">
      {iconPaths[name].map((d) => (
        <Path
          key={d}
          d={d}
          stroke={color}
          strokeWidth={strokeWidth}
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      ))}
    </Svg>
  );
}
