import { mount } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'
import { defineComponent, h, reactive, withDirectives } from 'vue'
import { vCyItems, vCyName, vTooltip } from './directives'

const page = reactive({ props: { env: 'testing' } as { env?: string } | undefined })

vi.mock('@inertiajs/vue3', () => ({ usePage: () => page }))

const tooltip = () => document.querySelector<HTMLElement>('[role="tooltip"]')

describe('v-tooltip', () => {
  function mountTooltip(text: string, placement?: 'bottom' | 'left') {
    const Host = defineComponent({
      props: { text: { type: String, default: '' } },
      setup: (props) => () =>
        withDirectives(h('button', 'Hover me'), [[vTooltip, props.text, undefined, placement ? { [placement]: true } : {}]]),
    })
    return mount(Host, { props: { text }, attachTo: document.body })
  }

  it('shows on hover and focus, and hides on leave, blur and Escape', async () => {
    const wrapper = mountTooltip('Starred contact')
    const button = wrapper.get('button')

    await button.trigger('mouseenter')
    expect(tooltip()?.textContent).toBe('Starred contact')
    expect(tooltip()?.classList).toContain('monica-tooltip--top')
    expect(button.attributes('aria-describedby')).toBe(tooltip()!.id)

    await button.trigger('mouseleave')
    expect(tooltip()).toBeNull()
    expect(button.attributes('aria-describedby')).toBeUndefined()

    await button.trigger('focusin')
    expect(tooltip()).not.toBeNull()
    await button.trigger('keydown', { key: 'Escape' })
    expect(tooltip()).toBeNull()

    await button.trigger('focusin')
    await button.trigger('focusout')
    expect(tooltip()).toBeNull()
    wrapper.unmount()
  })

  it('follows its value and placement', async () => {
    const wrapper = mountTooltip('Before', 'bottom')
    await wrapper.get('button').trigger('mouseenter')
    expect(tooltip()?.classList).toContain('monica-tooltip--bottom')

    await wrapper.setProps({ text: 'After' })
    expect(tooltip()?.textContent).toBe('After')

    await wrapper.setProps({ text: '' })
    expect(tooltip()).toBeNull()
    await wrapper.get('button').trigger('mouseenter')
    expect(tooltip()).toBeNull()

    await wrapper.setProps({ text: 'Back' })
    await wrapper.get('button').trigger('mouseenter')
    wrapper.unmount()
    expect(tooltip()).toBeNull()
  })
})

describe('v-cy-name and v-cy-items', () => {
  function mountCy(name: unknown, items: unknown) {
    return mount(
      defineComponent({
        props: { name: { type: null, default: null }, items: { type: null, default: null } },
        setup: (props) => () =>
          withDirectives(h('ul'), [
            [vCyName, props.name],
            [vCyItems, props.items],
          ]),
      }),
      { props: { name, items } },
    )
  }

  it('writes the evaluated value outside production', async () => {
    page.props = { env: 'local' }
    const wrapper = mountCy('contact-' + 4, [3, 5, 8])
    expect(wrapper.get('ul').attributes('cy-name')).toBe('contact-4')
    expect(wrapper.get('ul').attributes('cy-items')).toBe('3,5,8')

    await wrapper.setProps({ items: [3, 5] })
    expect(wrapper.get('ul').attributes('cy-items')).toBe('3,5')
  })

  it('writes nothing in production or before the page props exist', () => {
    page.props = { env: 'production' }
    expect(mountCy('save', [1]).get('ul').attributes()).not.toHaveProperty('cy-name')

    page.props = undefined
    expect(mountCy('save', [1]).get('ul').attributes()).not.toHaveProperty('cy-items')
  })
})
