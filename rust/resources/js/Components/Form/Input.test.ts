import { maxLength, required, url } from '@vuelidate/validators'
import { describe, expect, it } from 'vitest'
import Input from './Input.vue'
import { mountForm, mountValidated } from './testing'

describe('Input', () => {
  it('binds v-model and posts under id', async () => {
    const { wrapper, state } = mountValidated(Input, {}, 'Jo', { id: 'first_name', title: 'First name' })
    const input = wrapper.get('input')
    expect(input.element.value).toBe('Jo')
    expect(input.attributes('name')).toBe('first_name')
    expect(wrapper.get('label').attributes('for')).toBe(input.attributes('id'))
    await input.setValue('Joan')
    expect(state.field).toBe('Joan')
  })

  it('shows the required message only once the field is touched, naming the label over the title', async () => {
    const { wrapper } = mountValidated(Input, { required }, '', { title: 'Your name', label: 'Name' })
    expect(wrapper.find('small.error').exists()).toBe(false)
    await wrapper.get('input').trigger('change')
    expect(wrapper.get('small.error').text()).toBe('Name is required.')
    expect(wrapper.get('input').classes()).toContain('error')
    expect(wrapper.get('div').classes()).toContain('form-group-error')
  })

  it('reports maxLength with the rule max, numeric for number inputs', async () => {
    const text = mountValidated(Input, { maxLength: maxLength(5) }, 'abcdefg', { title: 'Nick' })
    await text.wrapper.get('input').trigger('keyup.enter')
    expect(text.wrapper.get('small.error').text()).toBe('Nick may not be greater than 5 characters.')

    const number = mountValidated(Input, { maxLength: maxLength(2) }, '123', { title: 'Age', inputType: 'number' })
    await number.wrapper.get('input').trigger('change')
    expect(number.wrapper.get('small.error').text()).toBe('Age may not be greater than 2.')
  })

  it('reports an invalid URL, and typing clears the errors', async () => {
    const { wrapper, v$ } = mountValidated(Input, { url }, 'not a url', { title: 'Website' })
    await wrapper.get('input').trigger('blur')
    expect(wrapper.get('small.error').text()).toBe('Website is not a valid URL.')
    await wrapper.get('input').trigger('input', { data: 'x' })
    expect(v$().$error).toBe(false)
    expect(wrapper.find('small.error').exists()).toBe(false)
  })

  it('emits submit on enter and sets width', async () => {
    const wrapper = mountForm(Input, { props: { modelValue: 'x', width: 50 } })
    await wrapper.get('input').trigger('keyup.enter')
    expect(wrapper.emitted('submit')).toEqual([['x']])
    expect(wrapper.get('input').attributes('style')).toBe('width: 50px;')
  })
})
