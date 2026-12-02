import { onBeforeUnmount, ref, type Ref } from 'vue'

/** A contact as `POST /people/search` returns it (PHP's Contact\ContactSearch resource). */
export interface SearchContact {
  id: number
  uuid?: string
  route: string
  complete_name: string
  initials: string
  description?: string | null
  is_me?: boolean
  is_starred?: boolean
  information: { avatar: { url: string | null; source?: string; default_avatar_color: string } }
}

/**
 * A row of ContactAutosuggest's list: a found contact, or the last row with id -1, which is
 * "Add new person" in the header search and "No results found" in ContactMultiSearch. Both carry
 * the text that was searched.
 */
export type Suggestion = (SearchContact & { keyword: string }) | { id: -1; keyword: string }

/**
 * The endpoint's two answers: a page of contacts (Laravel's resource collection, with `links` and
 * `meta`), or `{ noResults: "No results found" }` when nothing matches.
 */
export type SearchResponse = { data: SearchContact[] } | { noResults: string }

function xsrfToken(): string | null {
  const match = /(?:^|;\s*)XSRF-TOKEN=([^;]*)/.exec(document.cookie)
  return match ? decodeURIComponent(match[1]) : null
}

/**
 * Monica 4.x's `axios.post('people/search', { needle })`: a session (web) route, so it sends the
 * XSRF-TOKEN cookie back as X-XSRF-TOKEN the way axios did. Returns the matching contacts, or an
 * empty list for `noResults`.
 */
export async function searchContacts(needle: string): Promise<SearchContact[]> {
  const headers: Record<string, string> = {
    Accept: 'application/json',
    'Content-Type': 'application/json',
    'X-Requested-With': 'XMLHttpRequest',
  }
  const token = xsrfToken()
  if (token) {
    headers['X-XSRF-TOKEN'] = token
  }
  const response = await fetch('/people/search', {
    method: 'POST',
    credentials: 'same-origin',
    headers,
    body: JSON.stringify({ needle }),
  })
  if (!response.ok) {
    throw new Error(`people/search failed: ${response.status}`)
  }
  const body = (await response.json()) as SearchResponse
  return 'data' in body ? body.data : []
}

/** Full page loads, as Monica 4.x set `window.location`; the contact pages are not Inertia pages. */
export function visit(url: string) {
  window.location.assign(url)
}

/**
 * Debounced, cached search: `search(text)` shows a cached result at once, otherwise asks the
 * server `wait` ms after the last keystroke. Only the answer for the latest text is shown, so a
 * slow earlier answer cannot replace a newer one.
 */
export function useDebouncedSearch(wait: () => number, show: (text: string, contacts: SearchContact[]) => void) {
  const cache = new Map<string, SearchContact[]>()
  let timer: ReturnType<typeof setTimeout> | undefined
  let latest = ''

  function cancel() {
    clearTimeout(timer)
    timer = undefined
  }

  function search(text: string) {
    latest = text
    cancel()
    const cached = cache.get(text)
    if (cached) {
      show(text, cached)
      return
    }
    timer = setTimeout(async () => {
      const contacts = await searchContacts(text).catch(() => null)
      if (contacts === null) {
        return
      }
      cache.set(text, contacts)
      if (text === latest) {
        show(text, contacts)
      }
    }, wait())
  }

  onBeforeUnmount(cancel)

  return { search, cancel, clear: () => cache.clear() }
}

/**
 * Arrow keys move the highlight through `items`, Enter picks the highlighted one and Escape
 * closes the list, like vue-autosuggest and vue-select did.
 */
export function useListKeys<T>(items: Ref<T[]>, pick: (item: T) => void, close: () => void) {
  const highlighted = ref(-1)

  function onKeydown(event: KeyboardEvent) {
    switch (event.key) {
      case 'ArrowDown':
        event.preventDefault()
        highlighted.value = Math.min(highlighted.value + 1, items.value.length - 1)
        break
      case 'ArrowUp':
        event.preventDefault()
        highlighted.value = Math.max(highlighted.value - 1, -1)
        break
      case 'Enter': {
        const item = items.value[highlighted.value]
        if (item !== undefined) {
          event.preventDefault()
          pick(item)
        }
        break
      }
      case 'Escape':
        close()
        break
    }
  }

  return { highlighted, onKeydown }
}
