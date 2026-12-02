<script setup lang="ts">
import { computed, ref, type PropType } from 'vue'
import { useI18n } from 'vue-i18n'
import { displayDate, ruleFailed, ruleParams, type FieldValidator } from './validation'

/**
 * A date as `YYYY-MM-DD`, replacing Monica 4.x's @hokify/vuejs-datepicker with the browser's
 * date input: the browser shows its calendar and the locale's format, and the value the form
 * posts under `id` is already in the exchange format.
 */
const props = defineProps({
  id: { type: String, default: '' },
  modelValue: { type: String, default: '' },
  label: { type: String, default: '' },
  defaultDate: { type: String, default: '' },
  locale: { type: String, default: '' },
  showCalendarOnFocus: { type: Boolean, default: false },
  validator: { type: Object as PropType<FieldValidator | null>, default: null },
})

const emit = defineEmits<{ 'update:modelValue': [value: string] }>()

const { t, locale: i18nLocale } = useI18n()
const input = ref<HTMLInputElement>()

const value = computed(() => (props.modelValue !== '' ? props.modelValue : props.defaultDate))
const inputClass = computed(() => ['br2 f5 ba b--black-40 pa2 outline-0', { error: !!props.validator?.$error }])
const requiredMessage = computed(() => t('validation.vue.required', { field: props.label }))
const beforeMessage = computed(() =>
  t('validation.vue.max.numeric', {
    field: props.label,
    max: displayDate(ruleParams(props.validator, 'before').date, props.locale || i18nLocale.value),
  }),
)

function onInput(event: Event) {
  props.validator?.$touch()
  emit('update:modelValue', (event.target as HTMLInputElement).value)
}

function onFocus() {
  if (props.showCalendarOnFocus) {
    try {
      input.value?.showPicker?.()
    } catch {
      // Browsers only open the picker from a user gesture; a programmatic focus just focuses.
    }
  }
}

defineExpose({ focus: () => input.value?.focus() })
</script>

<template>
  <div :class="{ 'form-group-error': validator && validator.$error }">
    <div>
      <input
        ref="input"
        type="date"
        :name="id"
        :lang="locale || undefined"
        :aria-label="label || undefined"
        :value="value"
        :class="inputClass"
        @input="onInput"
        @focus="onFocus"
      />
    </div>
    <small v-if="ruleFailed(validator, 'required')" class="error">{{ requiredMessage }}</small>
    <small v-if="ruleFailed(validator, 'before')" class="error">{{ beforeMessage }}</small>
  </div>
</template>
