// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
import { useApi, useAuthedQuery } from './auth';
import { systemStatusSchema } from './schemas';

export function useSystemStatus() {
  const api = useApi();
  return useAuthedQuery({
    queryKey: ['status'],
    queryFn: () => api.get('/status', systemStatusSchema),
    refetchInterval: 10_000,
  });
}
