<script setup lang="ts">
import { computed, ref, useId, type PropType } from 'vue'
import { useI18n } from 'vue-i18n'
import { ruleFailed, ruleParams, type FieldValidator } from './validation'

const props = defineProps({
  modelValue: { type: [String, Number], default: '' },
  title: { type: String, default: '' },
  label: { type: String, default: null },
  id: { type: String, default: '' },
  placeholder: { type: String, default: '' },
  required: { type: Boolean, default: true },
  inputType: { type: String, default: '' },
  step: { type: String, default: '' },
  width: { type: Number, default: -1 },
  iclass: { type: [String, Array] as PropType<string | string[]>, default: '' },
  maxlength: { type: Number, default: null },
  validator: { type: Object as PropType<FieldValidator | null>, default: null },
})

const emit = defineEmits<{
  'update:modelValue': [value: string]
  submit: [value: string]
  blur: [value: string]
  change: [value: string]
}>()

const { t } = useI18n()
const input = ref<HTMLInputElement>()
const realid = props.id + useId()

const inputClass = computed(() => [
  props.iclass !== '' ? props.iclass : 'br2 f5 w-100 ba b--black-40 pa2 outline-0',
  { error: !!props.validator?.$error },
  'input',
])
const inputStyle = computed(() => (props.width >= 0 ? `width:${props.width}px` : ''))
const field = computed(() => (props.label && props.label.length > 0 ? props.label : props.title))
const requiredMessage = computed(() => t('validation.vue.required', { field: field.value }))
const urlMessage = computed(() => t('validation.vue.url', { field: field.value }))
const maxLengthMessage = computed(() =>
  t(`validation.vue.max.${props.inputType === 'number' ? 'numeric' : 'string'}`, {
    field: field.value,
    max: ruleParams(props.validator, 'maxLength').max ?? '',
  }),
)

const value = (event: Event) => (event.target as HTMLInputElement).value

function onInput(event: Event) {
  // Typing clears the errors until the field is left or submitted again.
  if (props.validator && (event as InputEvent).data !== undefined) {
    props.validator.$reset()
  }
  emit('update:modelValue', value(event))
}

function onSubmit(event: KeyboardEvent) {
  props.validator?.$touch()
  emit('submit', value(event))
}

function onBlur(event: FocusEvent) {
  if (props.validator && value(event) !== '') {
    props.validator.$touch()
  }
  emit('blur', value(event))
}

function onChange(event: Event) {
  props.validator?.$touch()
  emit('change', value(event))
}

defineExpose({ focus: () => input.value?.focus() })
</script>

<template>
  <div :class="{ 'form-group-error': validator && validator.$error }">
    <label v-if="title" :for="realid" class="mb2" :class="{ b: required, error: validator && validator.$error }">
      {{ title }}
    </label>
    <input
      :id="realid"
      ref="input"
      :type="inputType"
      autofocus
      :required="required"
      :name="id"
      :placeholder="placeholder"
      :class="inputClass"
      :style="inputStyle"
      :value="modelValue"
      :maxlength="maxlength"
      :step="step"
      @input="onInput"
      @blur="onBlur"
      @change="onChange"
      @keyup.enter="onSubmit"
    />
    <small v-if="ruleFailed(validator, 'required')" class="error">{{ requiredMessage }}</small>
    <small v-if="ruleFailed(validator, 'maxLength')" class="error">{{ maxLengthMessage }}</small>
    <small v-if="ruleFailed(validator, 'url')" class="error">{{ urlMessage }}</small>
  </div>
</template>

<style scoped>
.input {
  transition: all;
  transition-duration: 0.2s;
  border: 1px solid #c4cdd5;
}

.input:focus {
  border: 1px solid #5c6ac4;
}
</style>
