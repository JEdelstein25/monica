import { describe, expect, it } from 'vitest'
import Toggle from './Toggle.vue'
import { mountForm, mountValidated } from './testing'

describe('Toggle', () => {
  it('binds v-model and emits change like vue-js-toggle-button', async () => {
    const { wrapper, state } = mountValidated(Toggle, {}, false, { id: 'active', labels: true })
    const input = wrapper.get('input')
    expect(input.attributes()).toMatchObject({ type: 'checkbox', role: 'switch', name: 'active' })
    expect(wrapper.get('.toggle-label').text()).toBe('off')
    await input.setValue(true)
    expect(state.field).toBe(true)
    expect(wrapper.get('.toggle').classes()).toContain('toggled')
    expect(wrapper.get('.toggle-label').text()).toBe('on')
    const toggle = wrapper.findComponent(Toggle)
    expect(toggle.emitted('change')![0][0]).toMatchObject({ value: true, srcEvent: expect.any(Event) })
  })

  it('shows custom labels, the title and disabled state', () => {
    const wrapper = mountForm(Toggle, {
      props: { modelValue: true, title: 'Module', labels: { checked: 'yes', unchecked: 'no' }, disabled: true },
    })
    expect(wrapper.get('label.mb2').text()).toBe('Module')
    expect(wrapper.get('.toggle-label').text()).toBe('yes')
    expect(wrapper.get('input').attributes('disabled')).toBeDefined()
    expect(mountForm(Toggle).find('.toggle-label').exists()).toBe(false)
  })
})
