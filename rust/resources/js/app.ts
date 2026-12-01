import { createInertiaApp } from '@inertiajs/vue3'
import { createApp, h, type DefineComponent } from 'vue'

// Feature sections add their pages as resources/js/Pages/<Feature>/<Page>.vue, and handlers
// render them as inertia::render("<Feature>/<Page>", ...).
const pages = import.meta.glob<DefineComponent>('./Pages/**/*.vue')

createInertiaApp({
  resolve: (name) => {
    const page = pages[`./Pages/${name}.vue`]
    if (!page) {
      throw new Error(`Page not found: resources/js/Pages/${name}.vue`)
    }
    return page()
  },
  setup({ el, App, props, plugin }) {
    createApp({ render: () => h(App, props) })
      .use(plugin)
      .mount(el)
  },
  progress: { color: '#325776' },
})
