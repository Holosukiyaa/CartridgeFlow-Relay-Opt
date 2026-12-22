import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'
import { resolve } from 'node:path'

export default defineConfig({
  plugins: [react(), tailwindcss()],
  base: './',
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    rollupOptions: {
      input: {
        author: resolve(__dirname, 'author.html'),
        runtime: resolve(__dirname, 'runtime.html'),
      },
    },
  },
  server: {
    port: 5178,
    strictPort: true,
  },
})
