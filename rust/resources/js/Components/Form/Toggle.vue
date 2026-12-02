<script setup lang="ts">
import { computed, useId, type PropType } from 'vue'

/** vue-js-toggle-button's `labels`: `true` for on/off, or the text for each state. */
export type ToggleLabels = boolean | { checked?: string; unchecked?: string }

const props = defineProps({
  modelValue: { type: Boolean, default: false },
  title: { type: String, default: '' },
  labels: { type: [Boolean, Object] as PropType<ToggleLabels>, default: false },
  id: { type: String, default: '' },
  required: { type: Boolean, default: true },
  disabled: { type: Boolean, default: false },
  iclass: { type: String, default: '' },
})

// `change` keeps vue-js-toggle-button's payload.
const emit = defineEmits<{
  'update:modelValue': [value: boolean]
  change: [event: { value: boolean; srcEvent: Event }]
}>()

const realId = props.id + useId()

const text = computed(() => {
  if (props.labels === false) {
    return ''
  }
  const labels = props.labels === true ? { checked: 'on', unchecked: 'off' } : props.labels
  return (props.modelValue ? labels.checked : labels.unchecked) ?? ''
})

function onChange(event: Event) {
  const value = (event.target as HTMLInputElement).checked
  emit('update:modelValue', value)
  emit('change', { value, srcEvent: event })
}
</script>

<template>
  <div>
    <label v-if="title" :for="realId" class="mb2" :class="{ b: required }">
      {{ title }}
    </label>
    <label class="toggle" :class="[iclass, { toggled: modelValue, disabled }]">
      <input
        :id="realId"
        type="checkbox"
        role="switch"
        class="toggle-input"
        :name="id"
        :checked="modelValue"
        :disabled="disabled"
        @change="onChange"
      />
      <span class="toggle-core" aria-hidden="true"></span>
      <span v-if="text" class="toggle-label" :class="modelValue ? 'left' : 'right'">{{ text }}</span>
    </label>
  </div>
</template>

<style scoped>
/* vue-js-toggle-button's default look: 50x22, green when on, grey when off. */
.toggle {
  position: relative;
  display: inline-block;
  width: 50px;
  height: 22px;
  vertical-align: middle;
  cursor: pointer;
  user-select: none;
}

.toggle.disabled {
  cursor: default;
  opacity: 0.6;
}

.toggle-input {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  margin: 0;
  opacity: 0;
  cursor: inherit;
}

.toggle-core {
  display: block;
  width: 100%;
  height: 100%;
  border-radius: 11px;
  background-color: #bfcbd9;
  transition: background-color 0.3s;
}

.toggle-core::before {
  content: '';
  position: absolute;
  top: 3px;
  left: 3px;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background-color: #fff;
  transition: transform 0.3s;
}

.toggled .toggle-core {
  background-color: #75c791;
}

.toggled .toggle-core::before {
  transform: translateX(28px);
}

.toggle-input:focus-visible + .toggle-core {
  outline: 2px solid #5c6ac4;
  outline-offset: 2px;
}

.toggle-label {
  position: absolute;
  top: 0;
  line-height: 22px;
  font-size: 10px;
  font-weight: 600;
  color: #fff;
  pointer-events: none;
}

.toggle-label.left {
  left: 10px;
}

.toggle-label.right {
  right: 10px;
}
</style>
