import { defineConfig } from '@playwright/test'

export const ownerPassword = 'local-browser-test-password'

export default defineConfig({
  testDir: './tests/browser',
  webServer: {
    command: 'node tests/browser/server.mjs',
    env: { OKOSHKO_OWNER_PASSWORD: ownerPassword },
    wait: { stdout: /http:\/\/0\.0\.0\.0:(?<okoshko_test_port>\d+)/ },
    gracefulShutdown: { signal: 'SIGTERM', timeout: 5000 },
  },
})
