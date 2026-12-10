// Stub of APT's `web/background/IPC.ts`: the oracle never talks to the network or the host.
export const Host = {
  isElectron: false,
  proxy (): never { throw new Error('apt-oracle: no network access') },
  sendEvent (): void {},
  onEvent (): void {}
}
export const MainProcess = Host
