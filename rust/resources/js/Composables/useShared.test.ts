import { mount } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'
import { defineComponent, h, reactive } from 'vue'
import { useShared, type SharedProps } from './useShared'

const page = reactive({ props: {} as SharedProps & { errors: Record<string, string> } })

vi.mock('@inertiajs/vue3', () => ({ usePage: () => page }))

function render(props: SharedProps) {
  page.props = { ...props, errors: {} }
  return mount(
    defineComponent(() => {
      const { htmldir, locale, timezone, profileDefaultView } = useShared()
      return () => h('p', `${htmldir.value} ${locale.value} ${timezone.value} ${profileDefaultView.value}`)
    }),
  )
}

const shared: SharedProps = {
  auth: { user: { id: 7, name: 'Layla', timezone: 'Asia/Riyadh', profile_active_tab: 'notes', form_name_order: 'firstname' }, account_id: 3 },
  locale: 'ar',
  htmldir: 'rtl',
  env: 'testing',
  version: '4.1.2',
  support_email_address: 'support@monicahq.com',
  new_version: null,
  flash: { success: null, status: null },
}

describe('useShared', () => {
  it('reads what $root.htmldir, $root.locale and $root.timezone used to hold', () => {
    expect(render(shared).text()).toBe('rtl ar Asia/Riyadh notes')
  })

  it('falls back to UTC for guests', () => {
    expect(render({ ...shared, auth: { user: null, account_id: null }, locale: 'en', htmldir: 'ltr' }).text()).toBe(
      'ltr en UTC null',
    )
  })

  it('follows the page when Inertia navigates', async () => {
    const wrapper = render(shared)
    page.props = { ...shared, locale: 'fr', htmldir: 'ltr', errors: {} }
    await wrapper.vm.$nextTick()
    expect(wrapper.text()).toBe('ltr fr Asia/Riyadh notes')
  })
})
