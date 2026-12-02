import type { App } from 'vue'
import { vCyItems, vCyName, vTooltip } from './directives'

/**
 * Registers the shared directives on every page, as Monica 4.x's app.js did: `v-tooltip`,
 * `v-cy-name` and `v-cy-items`. The components themselves are imported where they are used.
 */
export default {
  install(app: App) {
    app.directive('tooltip', vTooltip)
    app.directive('cy-name', vCyName)
    app.directive('cy-items', vCyItems)
  },
}

declare module 'vue' {
  export interface GlobalDirectives {
    vTooltip: typeof vTooltip
    vCyName: typeof vCyName
    vCyItems: typeof vCyItems
  }
}
