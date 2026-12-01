import { describe, expect, it } from 'vitest'
import fixture from '../../frontend/tests/fixtures/trans_choice.json'
import { setLocale, trans, transChoice } from './app.i18n'

// The expected values were captured by running Monica 4.x's PHP trans_choice; the Rust test in
// rust/frontend/tests/lang.rs checks the same fixture.
describe('transChoice', () => {
  const expected = fixture.expected as Record<string, Record<string, string>>

  it.each(Object.keys(expected))('matches PHP for the release notice in %s', async (locale) => {
    await setLocale(locale)
    for (const [count, want] of Object.entries(expected[locale])) {
      const n = Number(count)
      expect(transChoice(fixture.key, n, { number: n }), `${locale} with ${n}`).toBe(want)
    }
  })

  it('covers en, fr, ru and ar', () => {
    expect(Object.keys(expected)).toEqual(expect.arrayContaining(['en', 'fr', 'ru', 'ar']))
  })

  it('takes inline conditions before plural rules', async () => {
    await setLocale('en')
    const line = '{0} none|{1} one :count|[2,4] few :count|[5,*] many :count'
    expect(transChoice(line, 0)).toBe('none')
    expect(transChoice(line, 3)).toBe('few 3')
    expect(transChoice(line, 7)).toBe('many 7')
    expect(transChoice('{0} none|a|b', 2)).toBe('a')
    // Monica 4.x's Vue lines in vue-i18n syntax keep working on the client.
    expect(transChoice('settings.personalization_genders_list_contact_number', 5)).toBe('5 contacts')
  })
})

describe('trans', () => {
  it('replaces and falls back like PHP', async () => {
    await setLocale('fr')
    expect(trans('validation.required', { attribute: 'email address' })).toBe(
      'Le champ email address est obligatoire.',
    )
    expect(trans('app.main_nav_dashboard')).toBe('Tableau de bord')
    expect(trans('app.does_not_exist')).toBe('app.does_not_exist')
    expect(trans('The :attribute must contain at least one letter.', { attribute: 'pw' })).toBe(
      'Le champ pw doit avoir au moins une lettre.',
    )
    await setLocale('en')
    expect(trans(':name :Name :NAME :names', { name: 'bob', names: 'many' })).toBe('bob Bob BOB many')
    expect(trans('validation.required', { ATTRIBUTE: 'x' })).toBe('The :attribute field is required.')
    await setLocale('xx')
    expect(trans('app.main_nav_dashboard')).toBe('Dashboard')
  })
})
