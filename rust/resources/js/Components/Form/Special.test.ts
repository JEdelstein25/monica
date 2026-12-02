import { flushPromises } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'
import { reactive } from 'vue'
import SpecialDate from './SpecialDate.vue'
import SpecialDeceased from './SpecialDeceased.vue'
import { mountForm } from './testing'

const page = reactive({
  props: {
    auth: { user: null, account_id: null },
    locale: 'en',
    htmldir: 'rtl',
    env: 'testing',
    version: '4.1.2',
    flash: { success: null, status: null },
    errors: {},
  },
})

vi.mock('@inertiajs/vue3', () => ({ usePage: () => page }))

const months = [
  { id: 1, name: 'January' },
  { id: 2, name: 'February' },
]
const days = [
  { id: 1, name: '1' },
  { id: 2, name: '2' },
]

/** The form fields that would post, as name → value, as a browser builds the form data set. */
function posted(root: Element) {
  const fields: Record<string, string> = {}
  for (const field of root.querySelectorAll<HTMLInputElement | HTMLSelectElement>('input[name], select[name]')) {
    const unchecked = field instanceof HTMLInputElement && ['checkbox', 'radio'].includes(field.type) && !field.checked
    if (field.name !== '' && !field.disabled && !unchecked) {
      fields[field.name] = field.value
    }
  }
  return fields
}

describe('SpecialDate', () => {
  it('starts on unknown and posts only the choice', () => {
    const wrapper = mountForm(SpecialDate, { props: { months, days } })
    expect(posted(wrapper.element)).toEqual({ birthdate: 'unknown' })
    expect(wrapper.findAll('label').map((l) => l.text())).toContain('I do not know this person’s age')
    // useShared's htmldir: rtl puts the margin on the other side.
    expect(wrapper.find('.form-check').classes()).toContain('ml2')
  })

  it('reveals and focuses the age field for an approximate age, and requires it', async () => {
    const wrapper = mountForm(SpecialDate, { props: { months, days, age: 30 }, attachTo: document.body })
    await wrapper.get('input[value="approximate"]').setValue(true)
    await flushPromises()
    const age = wrapper.get('input[name="age"]')
    expect(document.activeElement).toBe(age.element)
    expect(posted(wrapper.element)).toEqual({ birthdate: 'approximate', age: '30' })
    await age.setValue('')
    await age.trigger('change')
    expect(wrapper.get('small.error').text()).toBe('is required.')
    wrapper.unmount()
  })

  it('posts month, day and the reminder for a day and month', async () => {
    const wrapper = mountForm(SpecialDate, { props: { months, days, value: 'almost', month: 2, day: 1, reminder: true } })
    expect(posted(wrapper.element)).toEqual({ birthdate: 'almost', month: '2', day: '1', addReminder: 'addReminder' })
  })

  it('rejects an exact birthdate in the future', async () => {
    const wrapper = mountForm(SpecialDate, { props: { months, days, value: 'exact', birthdate: '1990-05-17' } })
    expect(posted(wrapper.element)).toEqual({ birthdate: 'exact', birthdayDate: '1990-05-17' })
    await wrapper.get('input[type="date"]').setValue(`${new Date().getFullYear() + 1}-01-01`)
    const today = new Intl.DateTimeFormat('en', { year: 'numeric', month: '2-digit', day: '2-digit' }).format(new Date())
    expect(wrapper.get('small.error').text()).toBe(`Birthday may not be greater than ${today}.`)
  })
})

describe('SpecialDeceased', () => {
  it('reveals the date once marked deceased and the date is known', async () => {
    const wrapper = mountForm(SpecialDeceased, { attachTo: document.body })
    const date = wrapper.get('input[type="date"]')
    expect(date.isVisible()).toBe(false)
    await wrapper.get('input[name="is_deceased"]').setValue(true)
    await wrapper.get('input[name="is_deceased_date_known"]').setValue(true)
    expect(date.isVisible()).toBe(true)
    await date.setValue('2001-02-03')
    expect(wrapper.find('small.error').exists()).toBe(false)
    const fields = posted(wrapper.element)
    expect(fields).toMatchObject({ is_deceased: 'true', is_deceased_date_known: 'true', deceased_date: '2001-02-03' })
    expect(fields).not.toHaveProperty('add_reminder_deceased')
    wrapper.unmount()
  })

  it('starts from its props, including the reminder', () => {
    const wrapper = mountForm(SpecialDeceased, {
      props: { value: true, date: '2001-02-03', reminder: true },
      attachTo: document.body,
    })
    expect(posted(wrapper.element)).toEqual({
      is_deceased: 'true',
      is_deceased_date_known: 'true',
      deceased_date: '2001-02-03',
      add_reminder_deceased: 'true',
    })
    expect(wrapper.get('input[type="date"]').isVisible()).toBe(true)
    wrapper.unmount()
  })
})
