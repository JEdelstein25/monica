import { createInertiaApp, router } from '@inertiajs/vue3'
import { createApp, h, type DefineComponent } from 'vue'
import { i18n, setLocale } from './app.i18n'
import sharedDirectives from './Components/plugin'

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
  async setup({ el, App, props, plugin }) {
    // Every page shares the request's locale (monica-frontend's HandleInertiaRequests); load its
    // lines before the first render and again whenever a visit changes it.
    await setLocale(props.initialPage.props.locale)
    router.on('navigate', (event) => {
      void setLocale(event.detail.page.props.locale)
    })
    createApp({ render: () => h(App, props) })
      .use(plugin)
      .use(i18n)
      .use(sharedDirectives)
      .mount(el)
  },
  progress: { color: '#325776' },
})
