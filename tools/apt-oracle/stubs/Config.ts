// Stub of APT's `web/Config.ts`: APT's default settings, as used by the user (contracts/config.md).
const priceCheck = {
  wmType: 'price-check',
  apiLatencySeconds: 2,
  collapseListings: 'api',
  smartInitialSearch: true,
  lockedInitialSearch: true,
  activateStockFilter: false,
  searchStatRange: 10,
  merchantOnly: true,
  defaultCurrency: null
}
const config = {
  leagueId: 'Standard',
  realm: 'pc-ggg',
  language: 'en',
  useIntlSite: false,
  accountName: '',
  widgets: [priceCheck]
}
export function AppConfig (type?: string): any {
  return type ? config.widgets.find(w => w.wmType === type) : config
}
export function poeWebApi (): string { return 'www.pathofexile.com' }
