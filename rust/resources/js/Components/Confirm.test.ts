import { enableAutoUnmount, mount } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import Confirm from './Confirm.vue'

vi.mock('@inertiajs/vue3', () => ({ usePage: () => ({ props: { env: 'testing' } }) }))

enableAutoUnmount(afterEach)

const dialog = () => document.body.querySelector<HTMLElement>('[role="dialog"]')
const confirmButton = () => dialog()!.querySelector<HTMLButtonElement>('button.btn-primary')!
const cancelLink = () => dialog()!.querySelector<HTMLAnchorElement>('a.btn')!

function mountConfirm() {
  return mount(Confirm, {
    attachTo: document.body,
    props: { name: 'deleteNote', title: 'Delete', message: 'Delete this note?' },
    slots: { default: 'Delete' },
  })
}

describe('Confirm', () => {
  it('resolves true when confirmed and false when cancelled', async () => {
    const wrapper = mountConfirm()

    const yes = wrapper.vm.ask()
    await nextTick()
    expect(dialog()!.textContent).toContain('Delete this note?')
    expect(confirmButton().textContent?.trim()).toBe('Confirm')
    expect(confirmButton().getAttribute('cy-name')).toBe('confirm-deleteNote')
    confirmButton().click()
    await expect(yes).resolves.toBe(true)
    await nextTick()
    expect(dialog()).toBeNull()

    const no = wrapper.vm.ask()
    await nextTick()
    cancelLink().click()
    await expect(no).resolves.toBe(false)
  })

  it('resolves false when the modal is dismissed with Escape', async () => {
    const wrapper = mountConfirm()
    const answer = wrapper.vm.ask()
    await nextTick()
    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))
    await expect(answer).resolves.toBe(false)
  })

  it('emits confirm or cancel from its link, as partials/Confirm did', async () => {
    const wrapper = mountConfirm()
    const link = wrapper.get('a')
    expect(link.attributes('title')).toBe('Delete')
    expect(link.classes()).toContain('pointer')

    await link.trigger('click')
    confirmButton().click()
    await vi.waitFor(() => expect(wrapper.emitted('confirm')).toHaveLength(1))

    await link.trigger('click')
    cancelLink().click()
    await vi.waitFor(() => expect(wrapper.emitted('cancel')).toHaveLength(1))
    expect(wrapper.emitted('confirm')).toHaveLength(1)
  })
})
