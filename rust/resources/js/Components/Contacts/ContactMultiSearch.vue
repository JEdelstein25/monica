<script setup lang="ts">
import { ref, watch } from 'vue'
import ContactAutosuggest from './ContactAutosuggest.vue'
import ContactMultiItem from './ContactMultiItem.vue'
import type { SearchContact, Suggestion } from './search'

/** A contact in the chosen list: search results, or the `contacts` a page passes. */
export type ChosenContact = Pick<SearchContact, 'id' | 'complete_name'> & Partial<SearchContact>

/**
 * Monica 4.x's people/ContactMultiSearch: picks several contacts, each posted as `contacts[]`,
 * with a delete link per contact. Chosen contacts are left out of the results.
 */
const props = withDefaults(
  defineProps<{
    id?: string | null
    title?: string | null
    required?: boolean
    placeholder?: string
    userContactId?: number
    contacts?: ChosenContact[]
  }>(),
  { id: null, title: null, required: true, placeholder: '', userContactId: 0, contacts: () => [] },
)

const items = ref<ChosenContact[]>([...props.contacts])
watch(
  () => props.contacts,
  (contacts) => (items.value = [...contacts]),
)

const notChosen = (contact: { id: number }) => !items.value.some((item) => item.id === contact.id)

function select(item: Suggestion) {
  if ('route' in item && item.id > 0 && notChosen(item)) {
    items.value.push(item)
  }
}

function remove(contact: ChosenContact) {
  items.value.splice(items.value.indexOf(contact), 1)
}
</script>

<template>
  <div>
    <ContactAutosuggest
      :id="id"
      :title="title"
      :required="required"
      :placeholder="placeholder"
      :filter="notChosen"
      :add-no-result="false"
      input-class="user-input-search-input"
      :overflow="true"
      @select="select"
    >
      <template #item="{ item }">
        <ContactMultiItem :item="item" />
      </template>
    </ContactAutosuggest>
    <ul class="contacts mt2">
      <li v-for="contact in items" :key="contact.id" class="contacts-list table-row">
        <div class="table-cell w-80">
          <strong>{{ contact.complete_name }}</strong>
        </div>
        <div class="table-cell actions">
          <a class="pointer" href="" @click.prevent="remove(contact)">
            {{ $t('app.delete') }}
          </a>
        </div>
        <input type="hidden" name="contacts[]" :value="contact.id" />
      </li>
    </ul>
  </div>
</template>
