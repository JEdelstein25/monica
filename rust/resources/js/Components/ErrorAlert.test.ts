import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import ErrorAlert from './ErrorAlert.vue'

const render = (errors: unknown) => mount(ErrorAlert, { props: { errors: errors as never } })
const lines = (wrapper: ReturnType<typeof render>) => wrapper.findAll('li').map((li) => li.text())

describe('ErrorAlert', () => {
  it('shows nothing without errors', () => {
    expect(render([]).html()).toBe('<!--v-if-->')
    expect(render({}).html()).toBe('<!--v-if-->')
  })

  it('shows an API error message, or its lines', () => {
    const single = render([{ error_code: 31, message: 'The contact can not be found' }])
    expect(single.findAll('p').map((p) => p.text())).toEqual([
      'Whoops! Something went wrong.',
      'The contact can not be found',
    ])

    const list = render([{ error_code: 32, message: ['First problem', 'Second problem'] }])
    expect(lines(list)).toEqual(['▪️ First problem', '▪️ Second problem'])
  })

  it('shows field lines but hides Laravel’s generic validation message', () => {
    const validation = { first_name: ['The first name field is required.'], email: ['The email must be valid.', 'Taken.'] }

    const unpacked = render(['The given data was invalid.', validation])
    expect(unpacked.findAll('p')).toHaveLength(1)
    expect(lines(unpacked)).toEqual([
      '▪️ The first name field is required.',
      '▪️ The email must be valid.',
      '▪️ Taken.',
    ])

    const body = render({ message: 'Too many contacts.', errors: { contacts: ['Limit reached.'] } })
    expect(body.findAll('p')[1].text()).toBe('Too many contacts.')
    expect(lines(body)).toEqual(['▪️ Limit reached.'])
  })

  it('shows the errors Inertia shares with a page', () => {
    expect(lines(render({ name: 'The name field is required.' }))).toEqual(['▪️ The name field is required.'])
  })
})
