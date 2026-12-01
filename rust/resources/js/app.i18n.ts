import { createI18n, type MessageCompiler, type MessageContext } from 'vue-i18n'
import en from '../../lang/en.json'

/**
 * Monica's translations on the client: vue-i18n over rust/lang/<locale>.json, the same files
 * monica-frontend's `lang` module reads, with Laravel's rules instead of vue-i18n's message
 * syntax. Lines are looked up as Laravel does (`app.main_nav_dashboard`, a JSON string, or
 * `webauthn::errors.login_failed`), `:name`, `:Name` and `:NAME` are replaced, and a call with a
 * count picks the `|` segment the way Laravel's MessageSelector does.
 *
 * One difference from PHP: Monica 4.x's Vue components wrote some lines in vue-i18n's syntax
 * (`{count} contact|{count} contacts`), so a leading `{identifier}` is kept as a placeholder
 * rather than stripped as a condition, and `{name}` placeholders are filled in too.
 */

type Values = Record<string, unknown>

const DEFAULT_LOCALE = 'en'
const others = import.meta.glob<{ default: Record<string, unknown> }>([
  '../../lang/*.json',
  '!../../lang/en.json',
])

/** `MessageSelector::getPluralIndex` for Monica's locales; every other locale takes the first form. */
export function pluralIndex(locale: string, n: number): number {
  switch (locale) {
    case 'da': case 'de': case 'el': case 'en': case 'es': case 'fa': case 'fi': case 'he':
    case 'it': case 'nl': case 'no': case 'pt': case 'sv':
      return n === 1 ? 0 : 1
    case 'fr':
      return n === 0 || n === 1 ? 0 : 1
    case 'hr': case 'ru': case 'uk':
      return n % 10 === 1 && n % 100 !== 11
        ? 0
        : n % 10 >= 2 && n % 10 <= 4 && (n % 100 < 10 || n % 100 >= 20) ? 1 : 2
    case 'cs':
      return n === 1 ? 0 : n >= 2 && n <= 4 ? 1 : 2
    case 'ar':
      return n === 0 ? 0 : n === 1 ? 1 : n === 2 ? 2
        : n % 100 >= 3 && n % 100 <= 10 ? 3 : n % 100 >= 11 && n % 100 <= 99 ? 4 : 5
    // id, ja, tr, vi, zh, and the hyphenated pt-BR, en-GB and zh-TW, which Laravel does not list.
    default:
      return 0
  }
}

/** PHP's trim(). */
const phpTrim = (value: string) => value.replace(/^[ \t\n\r\0\x0B]+|[ \t\n\r\0\x0B]+$/g, '')

/** `{condition}value` or `[condition]value`, unless the braces hold a vue-i18n placeholder. */
function splitCondition(segment: string): [string, string] | null {
  const match = /^[{[]([^[\]{}]*)[}\]]([\s\S]*)$/.exec(segment)
  if (!match || /^[A-Za-z_]\w*$/.test(match[1])) {
    return null
  }
  return [match[1], match[2]]
}

/** PHP 8's `$number <=> $string`. */
function compare(number: number, value: string): number {
  const trimmed = value.replace(/^[ \t\n\r\x0B\f]+|[ \t\n\r\x0B\f]+$/g, '')
  if (/\d/.test(trimmed) && /^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$/.test(trimmed)) {
    return Math.sign(number - Number(trimmed))
  }
  const text = String(number)
  return text < value ? -1 : text > value ? 1 : 0
}

function conditionMatches(condition: string, number: number): boolean {
  const comma = condition.indexOf(',')
  if (comma >= 0) {
    const from = condition.slice(0, comma)
    const to = condition.slice(comma + 1)
    if (to === '*' && compare(number, from) >= 0) return true
    if (from === '*' && compare(number, to) <= 0) return true
    if (compare(number, from) >= 0 && compare(number, to) <= 0) return true
  }
  return compare(number, condition) === 0
}

/** `MessageSelector::choose`. */
export function choose(line: string, number: number, locale: string): string {
  const segments = line.split('|')
  for (const segment of segments) {
    const condition = splitCondition(segment)
    if (condition && conditionMatches(condition[0], number)) {
      return phpTrim(condition[1])
    }
  }
  const stripped = segments.map((segment) => splitCondition(segment)?.[1] ?? segment)
  return stripped[pluralIndex(locale, number)] ?? stripped[0]
}

const ucfirst = (value: string) => value.charAt(0).toUpperCase() + value.slice(1)

/** `Translator::makeReplacements`: PHP's strtr, longest placeholder first, no rescanning. */
export function makeReplacements(line: string, replace: Values): string {
  const placeholders = new Map<string, string>()
  for (const [name, raw] of Object.entries(replace)) {
    const value = raw == null ? '' : String(raw)
    placeholders.set(`:${ucfirst(name)}`, ucfirst(value))
    placeholders.set(`:${name.toUpperCase()}`, value.toUpperCase())
    placeholders.set(`:${name}`, value)
  }
  if (placeholders.size === 0) {
    return line
  }
  const keys = [...placeholders.keys()].sort((a, b) => b.length - a.length)
  let result = ''
  let index = 0
  while (index < line.length) {
    const key = line[index] === ':' ? keys.find((key) => line.startsWith(key, index)) : undefined
    if (key) {
      result += placeholders.get(key)
      index += key.length
    } else {
      result += line[index]
      index += 1
    }
  }
  return result
}

/** vue-i18n's `{name}` placeholders, for the lines Monica 4.x's Vue components wrote. */
const fillPlaceholders = (line: string, values: Values) =>
  line.replace(/\{([A-Za-z_]\w*)\}/g, (whole, name: string) =>
    name in values && values[name] != null ? String(values[name]) : whole,
  )

/** `Translator::get`'s lookup in one locale; vue-i18n then falls back to `en`. */
function resolve(messages: unknown, key: string): string | null {
  const lines = messages as Record<string, any> | undefined
  const json = lines?.['*']?.[key]
  if (typeof json === 'string') {
    return json
  }
  const separator = key.indexOf('::')
  const namespace = separator >= 0 ? key.slice(0, separator) : null
  const rest = separator >= 0 ? key.slice(separator + 2) : key
  const dot = rest.indexOf('.')
  const group = dot >= 0 ? rest.slice(0, dot) : rest
  const item = dot >= 0 ? rest.slice(dot + 1) : null
  if (namespace === null && group === '*') {
    return null
  }
  const groupLines = lines?.[namespace === null ? group : `${namespace}::${group}`]
  let value: unknown = groupLines
  if (item !== null) {
    // Arr::get: the whole item as a key first, then a dot path.
    value = groupLines?.[item] ?? item.split('.').reduce<any>((at, part) => at?.[part], groupLines)
  }
  return typeof value === 'string' ? value : null
}

const compile: MessageCompiler = (message) => {
  const line = String(message)
  return ((context: MessageContext) => {
    const values = context.values as Values
    const { count, ...replace } = values
    if (typeof count !== 'number') {
      return fillPlaceholders(makeReplacements(line, values), values)
    }
    // Laravel replaces before choosing and again afterwards with `count` set.
    const chosen = choose(makeReplacements(line, replace), count, i18n.global.locale.value)
    return fillPlaceholders(makeReplacements(chosen, values), values)
  }) as ReturnType<MessageCompiler>
}

export const i18n = createI18n({
  legacy: false,
  locale: DEFAULT_LOCALE,
  fallbackLocale: DEFAULT_LOCALE,
  messages: { [DEFAULT_LOCALE]: en } as Record<string, any>,
  messageCompiler: compile,
  messageResolver: resolve,
  missingWarn: false,
  fallbackWarn: false,
})

/** Loads `locale`'s lines once (en ships with the app, the rest are separate chunks) and uses it. */
export async function setLocale(locale: string): Promise<void> {
  const load = others[`../../lang/${locale}.json`]
  if (load && !i18n.global.availableLocales.includes(locale)) {
    i18n.global.setLocaleMessage(locale, (await load()).default as any)
  }
  i18n.global.locale.value = locale
  document.documentElement.lang = locale
}

/** Laravel's `trans($key, $replace)` in the current locale; a missing key comes back as itself. */
export function trans(key: string, replace: Values = {}): string {
  const { count: _, ...values } = replace
  return i18n.global.t(key, values, { default: true })
}

/** Laravel's `trans_choice($key, $number, $replace)` in the current locale. */
export function transChoice(key: string, number: number, replace: Values = {}): string {
  return i18n.global.t(key, { ...replace, count: number }, { plural: number, default: true })
}
