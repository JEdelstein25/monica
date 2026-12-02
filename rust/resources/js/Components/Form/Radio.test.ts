import { describe, expect, it, vi } from 'vitest'
import { defineComponent, h, ref } from 'vue'
import Radio from './Radio.vue'
import { mountForm } from './testing'

describe('Radio', () => {
  it('binds v-model across a group, emitting the chosen value', async () => {
    const model = ref('unknown')
    const wrapper = mountForm(
      defineComponent(() => () =>
        ['unknown', 'exact'].map((value) =>
          h(Radio, {
            name: 'birthdate',
            value,
            modelValue: model.value,
            'onUpdate:modelValue': (v: unknown) => (model.value = v as string),
          }),
        ),
      ),
    )
    const [unknown, exact] = wrapper.findAll('input')
    expect(exact.attributes()).toMatchObject({ type: 'radio', name: 'birthdate', value: 'exact' })
    expect((unknown.element as HTMLInputElement).checked).toBe(true)
    await exact.setValue(true)
    expect(model.value).toBe('exact')
    expect((exact.element as HTMLInputElement).checked).toBe(true)
    expect((unknown.element as HTMLInputElement).checked).toBe(false)
  })

  it('emits change with its value and keeps the default slot as the label', async () => {
    const onChange = vi.fn()
    const onUpdate = vi.fn()
    const wrapper = mountForm(Radio, {
      props: { modelValue: '', value: 'almost', onChange, 'onUpdate:modelValue': onUpdate },
      slots: { default: 'Day and month' },
    })
    expect(wrapper.get('label').text()).toBe('Day and month')
    await wrapper.get('input').setValue(true)
    expect(onChange.mock.calls).toEqual([['almost']])
    expect(onUpdate.mock.calls).toEqual([['almost']])
  })
})
