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
