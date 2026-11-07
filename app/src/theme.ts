// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Design tokens taken from the WattWatch design preview (dark theme, IBM Plex).

export const colors = {
  bg: '#0E1318',
  card: '#161D25',
  border: '#2A3542',
  raised: '#1D2631',
  raisedBorder: '#3A4757',
  nav: '#111820',
  text: '#EAF0F6',
  muted: '#93A0AE',
  accent: '#F4B942',
  accentDim: '#8A6A2A',
  onAccent: '#1A1405',
  estimateBg: '#33290F',
  good: '#4DD4B0',
  goodBg: '#12332C',
  goodBorder: '#1F5B4C',
  goodTitle: '#9FE3D0',
  goodText: '#B9E8DB',
  danger: '#FF8F80',
  dangerBg: '#2A1513',
  dangerChip: '#3A1C19',
  dangerBorder: '#6B3A34',
  dangerMuted: '#E0BDB7',
  onDanger: '#2A0E0B',
  current: '#B9A2FF',
  temperature: '#FF8F70',
  humidity: '#6FAEFF',
  overlay: 'rgba(6,9,13,0.62)',
} as const;

export const fonts = {
  sans: 'IBMPlexSans_400Regular',
  sansMedium: 'IBMPlexSans_500Medium',
  sansSemiBold: 'IBMPlexSans_600SemiBold',
  mono: 'IBMPlexMono_400Regular',
  monoMedium: 'IBMPlexMono_500Medium',
} as const;

export const radius = { card: 20, tile: 16, control: 12, button: 14, pill: 999 } as const;
