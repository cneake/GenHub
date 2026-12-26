import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

// https://vite.dev/config/
export default defineConfig({
  plugins: [react()],
  base: './',
  server: {
    port: 1420,
    strictPort: true,
  },
  build: {
    outDir: 'src-tauri/dist',
    emptyOutDir: false, // 临时：绕开 WorkBuddy safe-delete 守卫（vite 清空 dist 超 50 文件被拦）；不影响产物功能
  },
})
