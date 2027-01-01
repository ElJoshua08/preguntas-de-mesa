import { defineConfig } from '@playwright/test'

const PORT = 8788

export default defineConfig({
  testDir: 'e2e',
  timeout: 45_000,
  fullyParallel: true,
  workers: 4,
  reporter: 'list',
  use: {
    baseURL: `http://127.0.0.1:${PORT}`,
    viewport: { width: 390, height: 780 },
    hasTouch: true,
    isMobile: true,
    locale: 'es-ES',
  },
  projects: [
    { name: 'chromium' },
    // The engine of the Linux app. It animates and scrolls in its own way.
    { name: 'webkit', testMatch: ['sheet.spec.ts', 'stop.spec.ts'], use: { browserName: 'webkit' } },
  ],
  webServer: {
    command: 'cargo run -p server',
    cwd: '..',
    url: `http://127.0.0.1:${PORT}/health`,
    env: { LISTEN: `127.0.0.1:${PORT}`, QUESTIONS: 'drafts', WEB_DIR: 'app/dist' },
    timeout: 240_000,
  },
})
