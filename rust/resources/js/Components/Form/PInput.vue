<script setup lang="ts">
import { computed, ref, useId, type PropType } from 'vue'

/**
 * The checkbox or radio behind Checkbox.vue and Radio.vue, replacing Monica 4.x's
 * pretty-checkbox-vue wrapper with a native input. Slots are the same: `default` and `label`
 * label the input, `extra` follows the label (such as a field revealed by the choice), and
 * `inputextra` follows the input.
 */
const props = defineProps({
  type: { type: String as PropType<'checkbox' | 'radio'>, default: 'checkbox' },
  name: { type: String, default: '' },
  value: { type: [String, Boolean], default: '' },
  // A boolean for a single checkbox, an array of values for a checkbox group, or the selected
  // value for a radio.
  modelValue: { type: [String, Boolean, Array] as PropType<string | boolean | unknown[]>, default: '' },
  iclass: { type: [String, Array] as PropType<string | string[]>, default: '' },
  fullClass: { type: [String, Array] as PropType<string | string[]>, default: '' },
  dclass: { type: [String, Array] as PropType<string | (string | Record<string, boolean>)[]>, default: '' },
  // pretty-checkbox's colour; kept so callers port unchanged, and exposed as a class.
  color: { type: [String, Array] as PropType<string | string[]>, default: '' },
  disabled: { type: Boolean, default: false },
  required: { type: Boolean, default: false },
})

const emit = defineEmits<{
  'update:modelValue': [value: string | boolean | unknown[]]
  change: [value: string | boolean | unknown[]]
}>()

const input = ref<HTMLInputElement>()
const inputId = (props.name || props.type) + useId()

const checked = computed(() => {
  const model = props.modelValue
  if (props.type === 'radio') {
    return model === props.value
  }
  if (Array.isArray(model)) {
    return model.includes(props.value)
  }
  return typeof model === 'boolean' ? model : model !== '' && model === props.value
})

const inputClass = computed(() =>
  props.fullClass !== '' ? props.fullClass : [props.iclass, `p-${props.color !== '' ? props.color : 'primary-o'}`],
)

function onChange(event: Event) {
  const isChecked = (event.target as HTMLInputElement).checked
  let value: string | boolean | unknown[]
  if (props.type === 'radio') {
    value = props.value
  } else if (Array.isArray(props.modelValue)) {
    value = isChecked
      ? [...props.modelValue, props.value]
      : props.modelValue.filter((item) => item !== props.value)
  } else {
    value = isChecked
  }
  emit('update:modelValue', value)
  emit('change', value)
}

defineExpose({ focus: () => input.value?.focus() })
</script>

<template>
  <div :class="dclass">
    <div class="form-check" :class="inputClass">
      <input
        :id="inputId"
        ref="input"
        :type="type"
        :name="name"
        :value="value"
        :checked="checked"
        :disabled="disabled"
        :required="required"
        @change="onChange"
      />
      <label v-if="$slots.default" :for="inputId" class="pointer"><slot></slot></label>
      <slot name="inputextra"></slot>
    </div>
    <div class="pointer">
      <label v-if="$slots.label" :for="inputId" class="pointer">
        <slot name="label"></slot>
      </label>
      <slot name="extra"></slot>
    </div>
  </div>
</template>

<style scoped>
/* pretty-checkbox's spacing: the input sits on the first line of its label, 1em before it. */
.form-check {
  display: flex;
  align-self: flex-start;
  align-items: center;
  gap: 0.5em;
  min-height: 1.5em;
  margin-inline-end: 1em;
}

.form-check input {
  width: 1.1em;
  height: 1.1em;
  margin: 0;
  accent-color: #5c6ac4;
  cursor: pointer;
}

.form-check input:disabled {
  cursor: default;
}
</style>
