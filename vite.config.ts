import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// In dev the Tauri window loads Vite (hot reload) and Vite forwards the API to the Rust server.
const backend = 'http://127.0.0.1:47800'

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    proxy: {
      '/api': backend,
      '/ws': { target: backend, ws: true },
    },
  },
  build: {
    target: 'es2022',
    chunkSizeWarningLimit: 1500,
  },
})
