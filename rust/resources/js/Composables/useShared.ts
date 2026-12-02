import { usePage } from '@inertiajs/vue3'
import { computed } from 'vue'

/** The signed-in user, as monica-frontend shares it with every page. */
export interface SharedUser {
  id: number
  name: string
  timezone: string | null
  profile_active_tab: string
  /** FormHelper::getNameOrderForForms: the name the contact forms ask for first. */
  form_name_order: 'firstname' | 'lastname'
}

/** The newer release the footer offers (Monica 4.x's partials/check). */
export interface NewVersion {
  latest_version: string
  releases_behind: number
  /** HTML, from the `instances` row the version check writes. */
  release_notes: string
}

/** The props monica-frontend's HandleInertiaRequests shares with every page. */
export interface SharedProps {
  auth: { user: SharedUser | null; account_id: number | null }
  locale: string
  htmldir: 'ltr' | 'rtl'
  env: string
  version: string
  support_email_address: string
  new_version: NewVersion | null
  flash: { success: string | null; status: string | null }
}

declare module '@inertiajs/core' {
  export interface InertiaConfig {
    sharedPageProps: SharedProps
  }
}

/**
 * The shared props, replacing Monica 4.x's `window.Laravel` and `$root.htmldir`,
 * `$root.locale` and `$root.timezone`.
 */
export function useShared() {
  const page = usePage()

  return {
    user: computed(() => page.props.auth.user),
    accountId: computed(() => page.props.auth.account_id),
    locale: computed(() => page.props.locale),
    htmldir: computed(() => page.props.htmldir),
    // Monica 4.x stores the timezone per user; guests and users without one get UTC.
    timezone: computed(() => page.props.auth.user?.timezone ?? 'UTC'),
    profileDefaultView: computed(() => page.props.auth.user?.profile_active_tab ?? null),
    env: computed(() => page.props.env),
    version: computed(() => page.props.version),
    supportEmailAddress: computed(() => page.props.support_email_address),
    newVersion: computed(() => page.props.new_version),
    flash: computed(() => page.props.flash),
    errors: computed(() => page.props.errors),
  }
}
