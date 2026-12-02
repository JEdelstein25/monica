import vue from '@vitejs/plugin-vue'
import laravel from 'laravel-vite-plugin'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [
    laravel({
      // The root page loads app.ts and the stylesheet for the page's direction (htmldir).
      // stripe.scss is its own entry, for the payment pages of section #10.
      input: [
        'resources/js/app.ts',
        'resources/css/app-ltr.scss',
        'resources/css/app-rtl.scss',
        'resources/css/stripe.scss',
      ],
    }),
    vue({
      template: {
        transformAssetUrls: { base: null, includeAbsolute: false },
      },
    }),
  ],
  css: {
    // Tachyons ships IE star hacks (`*zoom: 1`) that browsers ignore; let the minifier drop them.
    lightningcss: { errorRecovery: true },
    preprocessorOptions: {
      scss: {
        // The sheets keep Monica 4.x's @import structure and Bootstrap 4's Sass, which Dart Sass
        // only warns about until 3.0.
        silenceDeprecations: ['import', 'global-builtin', 'color-functions', 'slash-div', 'if-function', 'abs-percent'],
      },
    },
  },
  test: {
    environment: 'jsdom',
    include: ['resources/js/**/*.test.ts'],
  },
})
