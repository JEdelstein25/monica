<script setup lang="ts">
import { computed, ref, useId, watch } from 'vue'
import { useDebouncedSearch, useListKeys, type SearchContact } from './search'

/** A contact the select can show: search results, or the `defaultOptions` a page passes. */
export type SelectContact = Pick<SearchContact, 'id' | 'complete_name'> & Partial<SearchContact>

/**
 * Monica 4.x's people/ContactSelect without vue-select: picks one contact, searching as you type
 * and listing `defaultOptions` while the field is empty. The choice is posted as `name` in a
 * hidden field, and v-model holds the contact.
 */
const props = withDefaults(
  defineProps<{
    id?: string | null
    modelValue?: SelectContact | null
    name?: string
    title?: string
    required?: boolean
    /** The page's own contact, left out of the options. */
    userContactId?: number | null
    defaultOptions?: SelectContact[]
    placeholder?: string
    wait?: number
  }>(),
  {
    id: null,
    modelValue: null,
    name: '',
    title: '',
    required: true,
    userContactId: null,
    defaultOptions: () => [],
    placeholder: '',
    wait: 200,
  },
)

const emit = defineEmits<{ 'update:modelValue': [contact: SelectContact | null] }>()

const fallbackId = useId()
const inputId = computed(() => props.id || fallbackId)
const listId = useId()
const selected = ref<SelectContact | null>(props.modelValue)
watch(
  () => props.modelValue,
  (value) => (selected.value = value),
)

const text = ref('')
const open = ref(false)
const searched = ref<SelectContact[] | null>(null)
const options = computed(() =>
  (text.value === '' || searched.value === null ? props.defaultOptions : searched.value).filter(
    (contact) => contact.id !== props.userContactId,
  ),
)

const { search, cancel } = useDebouncedSearch(
  () => props.wait,
  (keyword, contacts) => {
    if (keyword === text.value) {
      searched.value = contacts
      highlighted.value = -1
    }
  },
)

function onInput() {
  open.value = true
  highlighted.value = -1
  if (text.value === '') {
    cancel()
    searched.value = null
  } else {
    search(text.value)
  }
}

function close() {
  cancel()
  open.value = false
  text.value = ''
  searched.value = null
  highlighted.value = -1
}

function pick(contact: SelectContact) {
  selected.value = contact
  emit('update:modelValue', contact)
  close()
}

function clearSelection() {
  selected.value = null
  emit('update:modelValue', null)
}

const { highlighted, onKeydown } = useListKeys(options, pick, close)
</script>

<template>
  <div>
    <p v-if="title" class="mb2" :class="{ b: required }">
      {{ title }}
    </p>
    <input type="hidden" :name="name" :value="selected ? selected.id : ''" />
    <div class="contact-select">
      <div class="contact-select__control">
        <span v-if="selected && !text" class="contact-select__selected">{{ selected.complete_name }}</span>
        <input
          :id="inputId"
          v-model="text"
          type="text"
          autocomplete="off"
          role="combobox"
          aria-autocomplete="list"
          :aria-expanded="open"
          :aria-controls="listId"
          :aria-activedescendant="highlighted >= 0 ? `${listId}-${highlighted}` : undefined"
          :placeholder="selected ? '' : placeholder"
          class="contact-select__search"
          @input="onInput"
          @focus="open = true"
          @blur="close"
          @keydown="onKeydown"
        />
        <button
          v-if="selected"
          type="button"
          class="contact-select__clear"
          :aria-label="$t('app.delete')"
          @mousedown.prevent
          @click="clearSelection"
        >
          ×
        </button>
      </div>
      <ul v-show="open && (options.length > 0 || text !== '')" :id="listId" role="listbox" class="contact-select__options">
        <li
          v-for="(contact, index) in options"
          :id="`${listId}-${index}`"
          :key="contact.id"
          role="option"
          :aria-selected="index === highlighted"
          :class="{ 'contact-select__option--highlighted': index === highlighted }"
          @mousedown.prevent
          @mouseenter="highlighted = index"
          @click="pick(contact)"
        >
          {{ contact.complete_name }}
        </li>
        <li v-if="options.length === 0 && text !== ''" class="contact-select__no-options">
          {{ $t('people.people_search_no_results') }}
        </li>
      </ul>
    </div>
  </div>
</template>

<style scoped>
.contact-select {
  position: relative;
}
.contact-select__control {
  display: flex;
  align-items: center;
  border: 1px solid rgba(60, 60, 60, 0.26);
  border-radius: 4px;
  padding: 0 4px;
  background: white;
}
.contact-select__selected {
  margin-right: 4px;
  white-space: nowrap;
}
.contact-select__search {
  flex: 1;
  border: 0;
  outline: 0;
  padding: 6px 4px;
  background: transparent;
}
.contact-select__clear {
  border: 0;
  background: transparent;
  cursor: pointer;
  font-size: 1.2em;
}
.contact-select__options {
  position: absolute;
  z-index: 100;
  width: 100%;
  max-height: 304px;
  overflow-y: auto;
  margin: 0;
  padding: 5px 0;
  list-style: none;
  background: white;
  border: 1px solid rgba(60, 60, 60, 0.26);
  border-top: 0;
  border-radius: 0 0 4px 4px;
}
.contact-select__options li {
  padding: 3px 20px;
  cursor: pointer;
}
.contact-select__option--highlighted {
  background: #5897fb;
  color: white;
}
.contact-select__no-options {
  text-align: center;
  cursor: default;
}
</style>
