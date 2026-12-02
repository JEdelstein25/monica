import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { i18n } from '../../app.i18n'
import ContactMultiSearch from './ContactMultiSearch.vue'
import ContactSearch from './ContactSearch.vue'
import ContactSelect from './ContactSelect.vue'
import * as search from './search'
import type { SearchContact } from './search'

function contact(id: number, name: string, initials: string): SearchContact {
  return {
    id,
    route: `http://php.localhost:8000/people/h:${id}`,
    complete_name: name,
    initials,
    information: { avatar: { url: null, default_avatar_color: '#b3d5fe' } },
  }
}

const john = contact(1, 'John Doe', 'JD')
const jane = contact(2, 'Jane Doe', 'JD')

/** The mocked `POST /people/search`: answers by needle, in PHP's two shapes. */
let answers: Record<string, unknown>
let fetchMock: ReturnType<typeof vi.fn>

beforeEach(() => {
  vi.useFakeTimers()
  answers = {}
  fetchMock = vi.fn(async (_url: string, init: RequestInit) => {
    const { needle } = JSON.parse(init.body as string) as { needle: string }
    const body = answers[needle] ?? { noResults: 'No results found' }
    return new Response(JSON.stringify(body), { status: 200 })
  })
  vi.stubGlobal('fetch', fetchMock)
})

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  document.cookie = 'XSRF-TOKEN=; expires=Thu, 01 Jan 1970 00:00:00 GMT'
})

const mountIt = <T>(component: T, props: Record<string, unknown> = {}) =>
  mount(component as never, { props: props as never, global: { plugins: [i18n] }, attachTo: document.body }) as VueWrapper

async function type(wrapper: VueWrapper, text: string) {
  const input = wrapper.get('input[type=text]')
  await input.setValue(text)
}

/** Lets the 200 ms debounce run and the mocked response arrive. */
async function settle() {
  await vi.advanceTimersByTimeAsync(200)
  await flushPromises()
}

const rows = (wrapper: VueWrapper) => wrapper.findAll('[role=option]')
const key = (wrapper: VueWrapper, name: string) => wrapper.get('input[type=text]').trigger('keydown', { key: name })

describe('searchContacts', () => {
  it('posts the needle to people/search with the XSRF token, like axios did', async () => {
    document.cookie = 'XSRF-TOKEN=abc%3D'
    answers.jo = { data: [john], links: {}, meta: {} }
    expect(await search.searchContacts('jo')).toEqual([john])
    const [url, init] = fetchMock.mock.calls[0] as [string, RequestInit]
    expect(url).toBe('/people/search')
    expect(init.method).toBe('POST')
    expect(JSON.parse(init.body as string)).toEqual({ needle: 'jo' })
    expect((init.headers as Record<string, string>)['X-XSRF-TOKEN']).toBe('abc=')
  })

  it('reads noResults as no contacts', async () => {
    expect(await search.searchContacts('zz')).toEqual([])
  })
})

describe('ContactSearch', () => {
  it('debounces: one request for the last text, 200 ms after the last keystroke', async () => {
    answers.joh = { data: [john] }
    const wrapper = mountIt(ContactSearch)
    await type(wrapper, 'j')
    await vi.advanceTimersByTimeAsync(150)
    await type(wrapper, 'jo')
    await vi.advanceTimersByTimeAsync(150)
    await type(wrapper, 'joh')
    await vi.advanceTimersByTimeAsync(199)
    expect(fetchMock).not.toHaveBeenCalled()
    await settle()
    expect(fetchMock).toHaveBeenCalledTimes(1)
    expect(JSON.parse((fetchMock.mock.calls[0][1] as RequestInit).body as string)).toEqual({ needle: 'joh' })
    expect(rows(wrapper).map((row) => row.text())).toEqual(['JDJohn Doe', '+ Add new person'])
  })

  it('answers a repeated text from the cache without another request', async () => {
    answers.jo = { data: [john] }
    const wrapper = mountIt(ContactSearch)
    await type(wrapper, 'jo')
    await settle()
    await type(wrapper, 'j')
    await settle()
    await type(wrapper, 'jo')
    expect(rows(wrapper)).toHaveLength(2)
    expect(fetchMock).toHaveBeenCalledTimes(2)
  })

  it('shows only the latest search when an earlier answer comes back late', async () => {
    let release!: () => void
    fetchMock.mockImplementationOnce(
      () => new Promise<Response>((resolve) => (release = () => resolve(new Response(JSON.stringify({ data: [jane] }))))),
    )
    answers.john = { data: [john] }
    const wrapper = mountIt(ContactSearch)
    await type(wrapper, 'ja')
    await settle()
    await type(wrapper, 'john')
    await settle()
    release()
    await flushPromises()
    expect(rows(wrapper)[0].text()).toContain('John Doe')
  })

  it('selects with the keyboard: arrows move the highlight and Enter opens the contact', async () => {
    const visit = vi.spyOn(search, 'visit').mockImplementation(() => {})
    answers.doe = { data: [john, jane] }
    const wrapper = mountIt(ContactSearch)
    await type(wrapper, 'doe')
    await settle()
    await key(wrapper, 'ArrowDown')
    await key(wrapper, 'ArrowDown')
    await key(wrapper, 'ArrowDown')
    await key(wrapper, 'ArrowUp')
    expect(rows(wrapper)[1].attributes('aria-selected')).toBe('true')
    expect(rows(wrapper)[1].classes()).toContain('autosuggest__results-item--highlighted')
    await key(wrapper, 'Enter')
    expect(visit).toHaveBeenCalledWith(jane.route)
    expect((wrapper.get('input[type=text]').element as HTMLInputElement).value).toBe('')
    expect(rows(wrapper)).toHaveLength(0)
  })

  it('closes the list on Escape', async () => {
    answers.doe = { data: [john] }
    const wrapper = mountIt(ContactSearch)
    await type(wrapper, 'doe')
    await settle()
    await key(wrapper, 'Escape')
    expect(rows(wrapper)).toHaveLength(0)
  })

  it.each([
    ['firstname', 'jean-luc PICARD de la barre', '/people/add?first_name=Jean-luc&last_name=Picard+De+La+Barre'],
    ['lastname', 'picard jean luc', '/people/add?first_name=Jean+Luc&last_name=Picard'],
    ['firstname', 'Jane Doe <jane@example.com>', '/people/add?first_name=Jane&last_name=Doe&email=jane%40example.com'],
    ['lastname', 'Doe Jane <jane@example.com>', '/people/add?first_name=Jane&last_name=Doe&email=jane%40example.com'],
    ['lastname', 'cher', '/people/add?last_name=Cher'],
  ])('adds a new person in %s order from "%s"', async (formNameOrder, typed, url) => {
    const visit = vi.spyOn(search, 'visit').mockImplementation(() => {})
    const wrapper = mountIt(ContactSearch, { formNameOrder })
    await type(wrapper, typed)
    await settle()
    expect(rows(wrapper).map((row) => row.text())).toEqual(['+ Add new person'])
    await rows(wrapper)[0].trigger('click')
    expect(visit).toHaveBeenCalledWith(url)
  })
})

describe('ContactMultiSearch', () => {
  it('shows the no-result message when nothing matches', async () => {
    const wrapper = mountIt(ContactMultiSearch)
    await type(wrapper, 'zz')
    await settle()
    expect(rows(wrapper).map((row) => row.text())).toEqual(['. No results found'])
  })

  it('adds picked contacts as contacts[] and leaves chosen ones out of the results', async () => {
    answers.doe = { data: [john, jane] }
    const wrapper = mountIt(ContactMultiSearch, { contacts: [john] })
    await type(wrapper, 'doe')
    await settle()
    expect(rows(wrapper).map((row) => row.text())).toEqual(['JD Jane Doe'])
    await key(wrapper, 'ArrowDown')
    await key(wrapper, 'Enter')
    const posted = () => wrapper.findAll('input[name="contacts[]"]').map((input) => input.attributes('value'))
    expect(posted()).toEqual(['1', '2'])

    await wrapper.findAll('a.pointer')[0].trigger('click')
    expect(posted()).toEqual(['2'])
  })

  it('picking "No results found" adds nothing', async () => {
    const wrapper = mountIt(ContactMultiSearch)
    await type(wrapper, 'zz')
    await settle()
    await rows(wrapper)[0].trigger('click')
    expect(wrapper.findAll('input[name="contacts[]"]')).toHaveLength(0)
  })
})

describe('ContactSelect', () => {
  const ada = { id: 3, complete_name: 'Ada Lovelace' }
  const me = { id: 9, complete_name: 'Me Myself' }

  it('lists the default options without the page contact while the field is empty', async () => {
    const wrapper = mountIt(ContactSelect, { defaultOptions: [ada, me], userContactId: 9 })
    await wrapper.get('input[type=text]').trigger('focus')
    expect(rows(wrapper).map((row) => row.text())).toEqual(['Ada Lovelace'])
    expect(fetchMock).not.toHaveBeenCalled()
  })

  it('searches after the debounce and picks with the keyboard into v-model and the hidden field', async () => {
    answers.doe = { data: [john, jane] }
    const wrapper = mountIt(ContactSelect, { name: 'existing_contact_id', defaultOptions: [ada] })
    await type(wrapper, 'doe')
    expect(rows(wrapper).map((row) => row.text())).toEqual(['Ada Lovelace'])
    await settle()
    expect(rows(wrapper).map((row) => row.text())).toEqual(['John Doe', 'Jane Doe'])
    await key(wrapper, 'ArrowDown')
    await key(wrapper, 'ArrowDown')
    await key(wrapper, 'Enter')
    expect(wrapper.emitted('update:modelValue')?.[0]).toEqual([jane])
    expect(wrapper.get('input[name=existing_contact_id]').attributes('value')).toBe('2')
    expect(wrapper.get('.contact-select__selected').text()).toBe('Jane Doe')
  })

  it('shows the no-result message when the search finds nothing', async () => {
    const wrapper = mountIt(ContactSelect, { defaultOptions: [ada] })
    await type(wrapper, 'zz')
    await settle()
    expect(rows(wrapper)).toHaveLength(0)
    expect(wrapper.get('.contact-select__no-options').text()).toBe('No results found')
  })

  it('follows v-model and clears', async () => {
    const wrapper = mountIt(ContactSelect, { name: 'metThroughId', modelValue: ada })
    expect(wrapper.get('input[name=metThroughId]').attributes('value')).toBe('3')
    await wrapper.setProps({ modelValue: john })
    expect(wrapper.get('.contact-select__selected').text()).toBe('John Doe')
    await wrapper.get('.contact-select__clear').trigger('click')
    expect(wrapper.emitted('update:modelValue')?.at(-1)).toEqual([null])
    expect(wrapper.get('input[name=metThroughId]').attributes('value')).toBe('')
  })
})
