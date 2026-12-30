import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  // Old Android WebViews are part of the audience.
  build: { target: ['es2020', 'chrome87'] },
  server: {
    strictPort: true,
    proxy: { '/ws': { target: 'ws://127.0.0.1:8787', ws: true } },
  },
})
