import { usePage } from '@inertiajs/vue3'
import type { Directive, DirectiveBinding } from 'vue'
import './tooltip.css'

type Placement = 'top' | 'bottom' | 'left' | 'right'
type TooltipBinding = DirectiveBinding<string | null | undefined, Placement>

interface TooltipState {
  text: string
  placement: Placement
  tip: HTMLElement | null
  show: () => void
  hide: () => void
  onKeydown: (event: KeyboardEvent) => void
}

const tooltips = new WeakMap<HTMLElement, TooltipState>()
let nextTooltipId = 0

function placementOf(binding: TooltipBinding): Placement {
  return (['bottom', 'left', 'right'] as const).find((side) => binding.modifiers[side]) ?? 'top'
}

function position(el: HTMLElement, tip: HTMLElement, placement: Placement) {
  const rect = el.getBoundingClientRect()
  const gap = 6
  const points: Record<Placement, [number, number]> = {
    top: [rect.left + rect.width / 2, rect.top - gap],
    bottom: [rect.left + rect.width / 2, rect.bottom + gap],
    left: [rect.left - gap, rect.top + rect.height / 2],
    right: [rect.right + gap, rect.top + rect.height / 2],
  }
  const [left, top] = points[placement]
  tip.style.left = `${left + window.scrollX}px`
  tip.style.top = `${top + window.scrollY}px`
}

/**
 * `v-tooltip="text"`, replacing vue-directive-tooltip: shows `text` on hover and focus, above the
 * element or wherever `.bottom`, `.left` or `.right` says. An empty value shows nothing.
 */
export const vTooltip: Directive<HTMLElement, string | null | undefined, Placement> = {
  mounted(el, binding) {
    const state: TooltipState = {
      text: binding.value ?? '',
      placement: placementOf(binding),
      tip: null,
      show() {
        if (state.tip || state.text === '') {
          return
        }
        const tip = document.createElement('div')
        tip.id = `monica-tooltip-${++nextTooltipId}`
        tip.className = `monica-tooltip monica-tooltip--${state.placement}`
        tip.setAttribute('role', 'tooltip')
        tip.textContent = state.text
        document.body.append(tip)
        position(el, tip, state.placement)
        el.setAttribute('aria-describedby', tip.id)
        state.tip = tip
      },
      hide() {
        state.tip?.remove()
        state.tip = null
        el.removeAttribute('aria-describedby')
      },
      onKeydown(event) {
        if (event.key === 'Escape') {
          state.hide()
        }
      },
    }
    tooltips.set(el, state)
    el.addEventListener('mouseenter', state.show)
    el.addEventListener('focusin', state.show)
    el.addEventListener('mouseleave', state.hide)
    el.addEventListener('focusout', state.hide)
    el.addEventListener('keydown', state.onKeydown)
  },
  updated(el, binding) {
    const state = tooltips.get(el)
    if (!state) {
      return
    }
    state.text = binding.value ?? ''
    state.placement = placementOf(binding)
    if (state.tip && state.text === '') {
      state.hide()
    } else if (state.tip) {
      state.tip.textContent = state.text
      state.tip.className = `monica-tooltip monica-tooltip--${state.placement}`
      position(el, state.tip, state.placement)
    }
  },
  beforeUnmount(el) {
    const state = tooltips.get(el)
    if (!state) {
      return
    }
    state.hide()
    el.removeEventListener('mouseenter', state.show)
    el.removeEventListener('focusin', state.show)
    el.removeEventListener('mouseleave', state.hide)
    el.removeEventListener('focusout', state.hide)
    el.removeEventListener('keydown', state.onKeydown)
    tooltips.delete(el)
  },
}

/**
 * Monica 4.x's testing directives: `v-cy-name="'save'"` sets the attribute `cy-name="save"` for
 * end-to-end tests to find the element by. Vue 3 hands directives the evaluated value, so they need
 * none of 4.x's eval. They write nothing when the shared `env` is production or not known yet.
 */
function testingAttribute(name: string): Directive<HTMLElement, unknown> {
  const apply = (el: HTMLElement, binding: DirectiveBinding<unknown>) => {
    const env = usePage().props?.env
    if (env === undefined || env === 'production') {
      return
    }
    el.setAttribute(name, String(binding.value ?? ''))
  }
  return { mounted: apply, updated: apply }
}

export const vCyName = testingAttribute('cy-name')
export const vCyItems = testingAttribute('cy-items')
