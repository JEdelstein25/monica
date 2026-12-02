import { required } from '@vuelidate/validators'
import { describe, expect, it } from 'vitest'
import Date from './Date.vue'
import { mountForm, mountValidated } from './testing'
import { before } from './validation'

describe('Date', () => {
  it('binds v-model as YYYY-MM-DD and posts under id', async () => {
    const { wrapper, state } = mountValidated(Date, {}, '1990-05-17', { id: 'birthdayDate' })
    const input = wrapper.get('input')
    expect(input.attributes('type')).toBe('date')
    expect(input.attributes('name')).toBe('birthdayDate')
    expect(input.element.value).toBe('1990-05-17')
    await input.setValue('1991-01-02')
    expect(state.field).toBe('1991-01-02')
  })

  it('shows defaultDate while the model is empty', () => {
    const wrapper = mountForm(Date, { props: { modelValue: '', defaultDate: '2020-02-29' } })
    expect(wrapper.get('input').element.value).toBe('2020-02-29')
  })

  it('shows the required message once a change touches it', async () => {
    const { wrapper } = mountValidated(Date, { required }, '2000-01-01', { label: 'Birthdate' })
    expect(wrapper.find('small.error').exists()).toBe(false)
    await wrapper.get('input').setValue('')
    expect(wrapper.get('small.error').text()).toBe('Birthdate is required.')
  })

  it('accepts the before date itself and rejects later days, showing the date in the locale', async () => {
    const { wrapper } = mountValidated(Date, { before: before('2020-03-04') }, '', { label: 'Birthdate', locale: 'en' })
    await wrapper.get('input').setValue('2020-03-04')
    expect(wrapper.find('small.error').exists()).toBe(false)
    await wrapper.get('input').setValue('2020-03-05')
    expect(wrapper.get('small.error').text()).toBe('Birthdate may not be greater than 03/04/2020.')
  })
})
