// Stub of APT's `web/background/Leagues.ts`: a fixed league, no network.
export const PERMANENT_SC = ['Standard', '標準模式']
export function useLeagues () {
  return {
    selectedId: { value: 'Standard' },
    selected: { value: { id: 'Standard', isPopular: true } },
    isLoading: { value: false },
    error: { value: null },
    list: { value: [] },
    load: async () => {}
  }
}
