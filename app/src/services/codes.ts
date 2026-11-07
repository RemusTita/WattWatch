// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
// Registration code helpers, matching the backend's normalisation
// (backend/src/auth/invites.rs): case, dashes, spaces and the WW prefix are ignored.

const CODE_LENGTH = 16;

function normaliseCode(input: string): string {
  const cleaned = input
    .toUpperCase()
    .replace(/[\s-]/g, '')
    .replace(/[IL]/g, '1')
    .replace(/O/g, '0');
  return cleaned.startsWith('WW') && cleaned.length === CODE_LENGTH + 2 ? cleaned.slice(2) : cleaned;
}

/** `true` once enough characters are typed to be worth checking. */
export function looksComplete(input: string): boolean {
  return normaliseCode(input).length === CODE_LENGTH;
}

export function roleSentence(kind: 'setup' | 'invite', role: 'admin' | 'viewer'): string {
  if (kind === 'setup') return 'Setup code accepted · you will be the admin';
  return `Invite code accepted · you will be ${role === 'admin' ? 'an admin' : 'a viewer'}`;
}
