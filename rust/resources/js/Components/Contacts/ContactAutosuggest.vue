<script setup lang="ts">
import { computed, ref, useId } from 'vue'
import { useDebouncedSearch, useListKeys, type SearchContact, type Suggestion } from './search'

/**
 * Monica 4.x's people/partials/ContactAutosuggest without vue-autosuggest: a text field that
 * searches contacts as you type and lists them under it. The `item` slot renders each row.
 * Picking a row emits `select` with it and empties the field.
 */
const props = withDefaults(
  defineProps<{
    id?: string | null
    title?: string | null
    required?: boolean
    /**
     * true: the list always ends with the id -1 row (the header's "Add new person").
     * false: the id -1 row only stands for "nothing found", when the search has no contacts.
     */
    addNoResult?: boolean
    placeholder?: string
    wait?: number
    minLen?: number
    overflow?: boolean
    inputClass?: string
    filter?: (contact: SearchContact) => boolean
  }>(),
  {
    id: null,
    title: null,
    required: true,
    addNoResult: true,
    placeholder: '',
    wait: 200,
    minLen: 1,
    overflow: false,
    inputClass: '',
    filter: () => true,
  },
)

const emit = defineEmits<{
  select: [item: Suggestion]
  blur: [event: FocusEvent]
}>()

defineSlots<{ item(props: { item: Suggestion }): unknown }>()

const realid = computed(() => props.id || 'autosuggest__input')
const listId = useId()
const text = ref('')
const items = ref<Suggestion[]>([])

const { search, cancel, clear } = useDebouncedSearch(
  () => props.wait,
  (keyword, contacts) => {
    const found: Suggestion[] = contacts.filter(props.filter).map((contact) => ({ ...contact, keyword }))
    if (props.addNoResult || found.length === 0) {
      found.push({ id: -1, keyword })
    }
    items.value = found
    highlighted.value = -1
  },
)

function update() {
  if (text.value.length < props.minLen) {
    cancel()
    items.value = []
    return
  }
  search(text.value)
}

function close() {
  cancel()
  items.value = []
  highlighted.value = -1
}

function pick(item: Suggestion) {
  emit('select', item)
  text.value = ''
  close()
}

const { highlighted, onKeydown } = useListKeys(items, pick, close)

function onBlur(event: FocusEvent) {
  close()
  emit('blur', event)
}

defineExpose({
  /** Forgets earlier answers, for when the contacts changed. */
  clearCache() {
    clear()
    items.value = []
  },
})
</script>

<template>
  <div>
    <label v-if="title" class="mb2" :class="{ b: required }" :for="realid">
      {{ title }}
    </label>
    <div class="autosuggest">
      <input
        :id="realid"
        v-model="text"
        type="text"
        autocomplete="off"
        role="combobox"
        aria-autocomplete="list"
        :aria-expanded="items.length > 0"
        :aria-controls="listId"
        :aria-activedescendant="highlighted >= 0 ? `${listId}-${highlighted}` : undefined"
        :placeholder="placeholder"
        :class="['form-control', inputClass]"
        @input="update"
        @focus="update"
        @keydown="onKeydown"
        @blur="onBlur"
      />
      <div class="autosuggest__results-container">
        <ul
          v-show="items.length > 0"
          :id="listId"
          role="listbox"
          :class="overflow ? 'autosuggest__results-overflow' : 'autosuggest__results'"
        >
          <li
            v-for="(item, index) in items"
            :id="`${listId}-${index}`"
            :key="item.id"
            role="option"
            :aria-selected="index === highlighted"
            class="autosuggest__results-item"
            :class="{ 'autosuggest__results-item--highlighted': index === highlighted }"
            @mousedown.prevent
            @mouseenter="highlighted = index"
            @click="pick(item)"
          >
            <slot name="item" :item="item" />
          </li>
        </ul>
      </div>
    </div>
  </div>
</template>

<style scoped>
.autosuggest__results-container {
  position: relative;
  width: 100%;
}
.autosuggest__results,
.autosuggest__results-overflow {
  position: absolute;
  width: 100%;
  z-index: 100;
  list-style: none;
  margin: 0;
  padding: 0;
}
.autosuggest__results-overflow {
  overflow: scroll;
  max-height: 361px;
}
.autosuggest__results-item {
  background: white;
  cursor: pointer;
}
.autosuggest__results-item:active,
.autosuggest__results-item:hover,
.autosuggest__results-item--highlighted {
  background: #f5f5f5;
}
</style>
