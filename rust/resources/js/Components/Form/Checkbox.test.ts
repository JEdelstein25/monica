import { describe, expect, it, vi } from 'vitest'
import Checkbox from './Checkbox.vue'
import { mountForm, mountValidated } from './testing'

describe('Checkbox', () => {
  it('binds a boolean v-model and emits change with it', async () => {
    const { wrapper, state } = mountValidated(Checkbox, {}, false, { name: 'is_deceased', value: true })
    const input = wrapper.get('input')
    expect(input.attributes()).toMatchObject({ type: 'checkbox', name: 'is_deceased', value: 'true' })
    expect((input.element as HTMLInputElement).checked).toBe(false)
    await input.setValue(true)
    expect(state.field).toBe(true)
    await wrapper.vm.$nextTick()
    expect((input.element as HTMLInputElement).checked).toBe(true)
    await input.setValue(false)
    expect(state.field).toBe(false)
  })

  it('adds and removes its value in an array v-model', async () => {
    const { wrapper, state } = mountValidated(Checkbox, {}, ['a', 'c'], { value: 'b' })
    await wrapper.get('input').setValue(true)
    expect(state.field).toEqual(['a', 'c', 'b'])
    await wrapper.get('input').setValue(false)
    expect(state.field).toEqual(['a', 'c'])
  })

  it('labels the input with the label slot, renders extra, and forwards change and disabled', async () => {
    const onChange = vi.fn()
    const wrapper = mountForm(Checkbox, {
      props: { modelValue: false, dclass: 'flex mb2', onChange },
      slots: { label: 'Remind me', extra: '<em>more</em>' },
    })
    const input = wrapper.get('input')
    expect(wrapper.get('label').text()).toBe('Remind me')
    expect(wrapper.get('label').attributes('for')).toBe(input.attributes('id'))
    expect(wrapper.find('em').text()).toBe('more')
    expect(wrapper.classes()).toEqual(['flex', 'mb2'])
    await input.setValue(true)
    expect(onChange.mock.calls).toEqual([[true]])
    await wrapper.setProps({ disabled: true })
    expect(input.attributes('disabled')).toBeDefined()
  })
})
