import { enableAutoUnmount, flushPromises, mount } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import { defineComponent, h, nextTick, ref } from 'vue'
import Modal from './Modal.vue'

enableAutoUnmount(afterEach)

const dialogs = () => [...document.body.querySelectorAll<HTMLElement>('[role="dialog"]')]
const overlays = () => [...document.body.querySelectorAll<HTMLElement>('.monica-modal-overlay')]

async function pressEscape() {
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))
  await nextTick()
}

function mountModal(props: Record<string, unknown> = {}) {
  return mount(Modal, {
    attachTo: document.body,
    props: { title: 'Delete gender', ...props },
    slots: { default: 'Are you sure?', button: '<button class="ok">OK</button>' },
  })
}

describe('Modal', () => {
  it('opens and closes through its ref, as sweet-modal did', async () => {
    const wrapper = mountModal()
    expect(dialogs()).toHaveLength(0)

    wrapper.vm.open()
    await flushPromises()
    const [dialog] = dialogs()
    expect(dialog.textContent).toContain('Are you sure?')
    expect(dialog.querySelector('.ok')).not.toBeNull()
    expect(dialog.getAttribute('aria-modal')).toBe('true')
    expect(document.getElementById(dialog.getAttribute('aria-labelledby')!)?.textContent?.trim()).toBe(
      'Delete gender',
    )
    expect(document.activeElement).toBe(dialog)
    expect(document.body.style.overflow).toBe('hidden')

    wrapper.vm.close()
    await nextTick()
    expect(dialogs()).toHaveLength(0)
    expect(document.body.style.overflow).toBe('')
    expect(wrapper.emitted('open')).toHaveLength(1)
    expect(wrapper.emitted('close')).toHaveLength(1)
  })

  it('closes on Escape, the close button and the overlay, and updates v-model', async () => {
    const wrapper = mountModal({ modelValue: true, 'onUpdate:modelValue': (v: boolean) => wrapper.setProps({ modelValue: v }) })
    await nextTick()

    await pressEscape()
    expect(dialogs()).toHaveLength(0)
    expect(wrapper.emitted('update:modelValue')).toEqual([[false]])

    await wrapper.setProps({ modelValue: true })
    dialogs()[0].querySelector<HTMLButtonElement>('.monica-modal__close')!.click()
    await nextTick()
    expect(dialogs()).toHaveLength(0)

    await wrapper.setProps({ modelValue: true })
    // A click inside the box must not close it; one on the overlay around it does.
    dialogs()[0].click()
    await nextTick()
    expect(dialogs()).toHaveLength(1)
    overlays()[0].click()
    await nextTick()
    expect(dialogs()).toHaveLength(0)
  })

  it('stays open on Escape and overlay clicks when blocking', async () => {
    const wrapper = mountModal({ blocking: true, hideCloseButton: true })
    wrapper.vm.open()
    await nextTick()

    await pressEscape()
    overlays()[0].click()
    await nextTick()
    expect(dialogs()).toHaveLength(1)
    expect(dialogs()[0].querySelector('.monica-modal__close')).toBeNull()

    wrapper.vm.close()
    await nextTick()
    expect(dialogs()).toHaveLength(0)
  })

  it('closes only the top modal on Escape and gives focus back', async () => {
    const opener = document.createElement('button')
    document.body.append(opener)
    opener.focus()

    const outer = ref<InstanceType<typeof Modal>>()
    const inner = ref<InstanceType<typeof Modal>>()
    mount(
      defineComponent(() => () => [
        h(Modal, { ref: outer, title: 'Outer' }, () => 'outer body'),
        h(Modal, { ref: inner, title: 'Inner' }, () => 'inner body'),
      ]),
      { attachTo: document.body },
    )
    outer.value!.open()
    await nextTick()
    inner.value!.open()
    await nextTick()
    expect(dialogs()).toHaveLength(2)

    await pressEscape()
    expect(dialogs().map((dialog) => dialog.textContent)).toEqual([expect.stringContaining('outer body')])
    expect(document.body.style.overflow).toBe('hidden')

    await pressEscape()
    expect(dialogs()).toHaveLength(0)
    expect(document.activeElement).toBe(opener)
    opener.remove()
  })
})
