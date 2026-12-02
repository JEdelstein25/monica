import { required } from '@vuelidate/validators'
import { describe, expect, it } from 'vitest'
import Select from './Select.vue'
import { mountForm, mountValidated } from './testing'

const flat = [
  { id: 1, name: 'Brother' },
  { id: 2, name: 'Sister' },
  { id: 3, name: 'Cousin' },
]

describe('Select', () => {
  it('binds v-model, emitting the option value as a string', async () => {
    const { wrapper, state } = mountValidated(Select, {}, 2, { id: 'relationship', options: flat, excludedId: 3 })
    const select = wrapper.get('select')
    expect(select.attributes('name')).toBe('relationship')
    expect(wrapper.findAll('option').map((o) => o.text())).toEqual(['Brother', 'Sister'])
    expect((select.element as HTMLSelectElement).value).toBe('2')
    await select.setValue('1')
    expect(state.field).toBe('1')
    expect((select.element as HTMLSelectElement).selectedOptions[0].text).toBe('Brother')
  })

  it('renders an object of groups as optgroups, excluding excludedId in each', () => {
    const wrapper = mountForm(Select, {
      props: {
        modelValue: 4,
        excludedId: 2,
        options: {
          family: { name: 'Family', options: flat.slice(0, 2) },
          work: { name: 'Work', options: [{ id: 4, name: 'Boss' }, { id: 5, name: 'Colleague' }] },
        },
      },
    })
    const groups = wrapper.findAll('optgroup')
    expect(groups.map((g) => g.attributes('label'))).toEqual(['Family', 'Work'])
    expect(groups.map((g) => g.findAll('option').map((o) => o.text()))).toEqual([['Brother'], ['Boss', 'Colleague']])
    expect((wrapper.get('select').element as HTMLSelectElement).selectedOptions[0].text).toBe('Boss')
  })

  it('shows the required message once touched', async () => {
    const { wrapper, v$ } = mountValidated(Select, { required }, '', { title: 'Gender', options: flat })
    expect(wrapper.find('small.error').exists()).toBe(false)
    v$().$touch()
    await wrapper.vm.$nextTick()
    expect(wrapper.get('small.error').text()).toBe('Gender is required.')
    await wrapper.get('select').setValue('2')
    expect(wrapper.find('small.error').exists()).toBe(false)
  })
})
