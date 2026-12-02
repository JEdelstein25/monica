<script setup lang="ts">
import { computed, ref, useId, type PropType } from 'vue'
import { useI18n } from 'vue-i18n'
import { ruleFailed, type FieldValidator } from './validation'

export interface SelectOption {
  id: string | number
  name: string
}

/** Options grouped under `<optgroup>`s, keyed by anything. */
export type SelectOptionGroups = Record<string, { name: string; options: SelectOption[] }>

const props = defineProps({
  modelValue: { type: [String, Number], default: '' },
  options: { type: [Array, Object] as PropType<SelectOption[] | SelectOptionGroups>, default: () => [] },
  title: { type: String, default: '' },
  label: { type: String, default: null },
  id: { type: String, default: '' },
  excludedId: { type: Number, default: -1 },
  required: { type: Boolean, default: true },
  iclass: { type: String, default: '' },
  validator: { type: Object as PropType<FieldValidator | null>, default: null },
})

// Like Monica 4.x, the selected option's value is emitted as the string the DOM holds.
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()

const { t } = useI18n()
const select = ref<HTMLSelectElement>()
const realid = props.id + useId()

const selected = computed({
  get: () => props.modelValue,
  set: (value) => {
    props.validator?.$touch()
    emit('update:modelValue', String(value))
  },
})

const selectClass = computed(() => [
  props.iclass !== '' ? props.iclass : 'br2 f5 w-100 ba b--black-40 pa2 outline-0',
  { error: !!props.validator?.$error },
  'select',
])
const field = computed(() => (props.label && props.label.length > 0 ? props.label : props.title))
const requiredMessage = computed(() => t('validation.vue.required', { field: field.value }))

const filterExclude = (options: SelectOption[]) => options.filter((option) => option.id !== props.excludedId)

defineExpose({ focus: () => select.value?.focus() })
</script>

<template>
  <div :class="{ 'form-group-error': validator && validator.$error }">
    <label v-if="title" :for="realid" class="mb2" :class="{ b: required, error: validator && validator.$error }">
      {{ title }}
    </label>
    <select :id="realid" ref="select" v-model="selected" :name="id" :required="required" :class="selectClass">
      <template v-if="Array.isArray(options)">
        <option v-for="option in filterExclude(options)" :key="option.id" :value="option.id">
          {{ option.name }}
        </option>
      </template>
      <template v-else>
        <optgroup v-for="(optgroup, index) in options" :key="index" :label="optgroup.name">
          <option v-for="option in filterExclude(optgroup.options)" :key="option.id" :value="option.id">
            {{ option.name }}
          </option>
        </optgroup>
      </template>
    </select>
    <small v-if="ruleFailed(validator, 'required')" class="error">{{ requiredMessage }}</small>
  </div>
</template>

<style scoped>
.select {
  height: 34px;
  transition: all;
  transition-duration: 0.2s;
  border: 1px solid #c4cdd5;
}

.select:focus {
  border: 1px solid #5c6ac4;
}
</style>
