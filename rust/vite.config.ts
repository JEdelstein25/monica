import vue from '@vitejs/plugin-vue'
import laravel from 'laravel-vite-plugin'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [
    laravel({
      // The root page loads app.ts and the stylesheet for the page's direction (htmldir).
      input: ['resources/js/app.ts', 'resources/css/app-ltr.scss', 'resources/css/app-rtl.scss'],
    }),
    vue({
      template: {
        transformAssetUrls: { base: null, includeAbsolute: false },
      },
    }),
  ],
  test: {
    environment: 'jsdom',
    include: ['resources/js/**/*.test.ts'],
  },
})
