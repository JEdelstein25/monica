import { enableAutoUnmount, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import Notifications from './Notifications.vue'
import { notify } from './notify'

enableAutoUnmount(afterEach)

beforeEach(() => {
  vi.useFakeTimers()
})

afterEach(() => {
  vi.useRealTimers()
})

describe('Notifications', () => {
  it('shows a notification of its group and removes it after the duration', async () => {
    const wrapper = mount(Notifications, { props: { group: 'main', position: 'bottom right', duration: 3000 } })

    notify({ group: 'main', title: 'Changes saved', type: 'success' })
    notify({ group: 'subscription', title: 'Elsewhere' })
    await nextTick()

    const items = wrapper.findAll('.monica-notification')
    expect(items).toHaveLength(1)
    expect(items[0].text()).toBe('Changes saved')
    expect(items[0].classes()).toContain('monica-notification--success')
    expect(items[0].attributes('role')).toBe('status')

    vi.advanceTimersByTime(2999)
    await nextTick()
    expect(wrapper.findAll('.monica-notification')).toHaveLength(1)

    vi.advanceTimersByTime(1)
    await nextTick()
    expect(wrapper.findAll('.monica-notification')).toHaveLength(0)
  })

  it('lets a notification set its own duration, keep itself, and be clicked away', async () => {
    const wrapper = mount(Notifications, { props: { group: 'mfa', duration: 5000 } })

    notify({ group: 'mfa', title: 'Short', duration: 100 })
    notify({ group: 'mfa', title: 'Sticky', text: 'Until clicked', type: 'error', duration: -1 })
    await nextTick()
    // Top outlets show the newest first.
    expect(wrapper.findAll('.monica-notification__title').map((title) => title.text())).toEqual(['Sticky', 'Short'])
    expect(wrapper.get('.monica-notification--error').attributes('role')).toBe('alert')

    vi.advanceTimersByTime(100)
    await nextTick()
    expect(wrapper.findAll('.monica-notification__title').map((title) => title.text())).toEqual(['Sticky'])

    vi.advanceTimersByTime(60_000)
    await nextTick()
    await wrapper.get('.monica-notification').trigger('click')
    expect(wrapper.findAll('.monica-notification')).toHaveLength(0)
  })

  it('stops listening when unmounted', async () => {
    const wrapper = mount(Notifications, { props: { group: 'main' } })
    wrapper.unmount()
    expect(() => notify({ group: 'main', title: 'Nobody listens' })).not.toThrow()
    expect(vi.getTimerCount()).toBe(0)
  })
})
