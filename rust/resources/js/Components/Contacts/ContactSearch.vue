<script setup lang="ts">
import ContactAutosuggest from './ContactAutosuggest.vue'
import ContactItem from './ContactItem.vue'
import { visit, type Suggestion } from './search'

/**
 * The header search (Monica 4.x's people/ContactSearch). Picking a contact opens it; picking
 * "Add new person" opens people/add with the typed name, and email when typed as
 * `First Last <email@example.com>`, split in the user's form name order.
 */
const props = withDefaults(
  defineProps<{
    title?: string | null
    required?: boolean
    placeholder?: string
    /** FormHelper::getNameOrderForForms: `firstname` or `lastname`, the name typed first. */
    formNameOrder?: string
  }>(),
  { title: null, required: true, placeholder: '', formNameOrder: 'firstname' },
)

/** lodash's capitalize, which Monica 4.x used: first letter upper case, the rest lower case. */
const capitalize = (name: string) => name.charAt(0).toUpperCase() + name.slice(1).toLowerCase()

/** The people/add URL for the "Add new person" row. */
function addUrl(keyword: string): string {
  // `first last <email@example.com>`, https://stackoverflow.com/questions/9558608
  const match = keyword.trim().match(/(.*[^\s*<])?\s*<(.*)>/)
  const names = (match === null ? keyword.trim() : (match[1] ?? '')).split(' ').map(capitalize)
  const email = match?.[2]

  const [firstName, lastName] =
    props.formNameOrder === 'firstname'
      ? [names[0], names.slice(1).join(' ')]
      : [names.slice(1).join(' '), names[0]]

  const params = new URLSearchParams()
  if (firstName) params.set('first_name', firstName)
  if (lastName) params.set('last_name', lastName)
  if (email) params.set('email', email)
  const query = params.toString()
  return '/people/add' + (query !== '' ? `?${query}` : '')
}

function select(item: Suggestion) {
  visit('route' in item ? item.route : addUrl(item.keyword))
}
</script>

<template>
  <div>
    <ContactAutosuggest
      :title="title"
      :required="required"
      :placeholder="placeholder"
      input-class="header-search-input"
      @select="select"
    >
      <template #item="{ item }">
        <ContactItem :item="item" />
      </template>
    </ContactAutosuggest>
  </div>
</template>
