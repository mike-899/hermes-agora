import { sveltekit } from '@sveltejs/kit/vite'
import { defineConfig } from 'vite'

// En dev, /ws va al Hub local.
export default defineConfig({
  plugins: [sveltekit()],
  server: { proxy: { '/ws': { target: 'ws://127.0.0.1:7001', ws: true } } }
})
