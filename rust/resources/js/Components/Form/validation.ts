import type { BaseValidation } from '@vuelidate/core'
import { helpers } from '@vuelidate/validators'

/**
 * A field of a @vuelidate/core 2 `useVuelidate()` result (`v$.value.name`), passed to the form
 * components as `validator` the way Monica 4.x passed vuelidate 0.7's `$v.name`.
 */
export type FieldValidator = BaseValidation

/**
 * Whether `rule` failed on a touched field. vuelidate 0.7 exposed `validator.required === false`;
 * @vuelidate/core 2 exposes `validator.required.$invalid`.
 */
export function ruleFailed(validator: FieldValidator | null, rule: string): boolean {
  return !!validator && validator.$error && !!validator[rule]?.$invalid
}

/** A rule's params, such as `maxLength`'s `max` or `before`'s `date`. */
export function ruleParams(validator: FieldValidator | null, rule: string): Record<string, unknown> {
  return validator?.[rule]?.$params ?? {}
}

/** Today as `YYYY-MM-DD` in the browser's time zone. */
export function today(): string {
  const now = new Date()
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`
}

/**
 * Monica 4.x's `before` rule for `YYYY-MM-DD` values: `moment(value).isBefore(moment())`, which
 * accepts today (its midnight is before now) and rejects later days. Empty values pass.
 */
export const before = (date: string) =>
  helpers.withParams(
    { type: 'before', date },
    (value: unknown) => !helpers.req(value) || String(value) <= date,
  )

/** A `YYYY-MM-DD` date in the locale's short numeric format, as moment's `L` showed it. */
export function displayDate(date: unknown, locale?: string): string {
  if (date === '' || date == null) {
    return ''
  }
  const match = typeof date === 'string' ? /^(\d{4})-(\d{2})-(\d{2})$/.exec(date) : null
  const value = match ? new Date(Number(match[1]), Number(match[2]) - 1, Number(match[3])) : new Date(date as string)
  if (Number.isNaN(value.getTime())) {
    return String(date)
  }
  return new Intl.DateTimeFormat(locale || undefined, { year: 'numeric', month: '2-digit', day: '2-digit' }).format(value)
}
