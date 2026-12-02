<script setup lang="ts">
import { computed, useId } from 'vue'

const props = defineProps({
  modelValue: { type: String, default: '' },
  label: { type: String, default: '' },
  id: { type: String, default: '' },
  placeholder: { type: String, default: '' },
  required: { type: Boolean, default: true },
  width: { type: Number, default: -1 },
  rows: { type: Number, default: 0 },
})

const emit = defineEmits<{ 'update:modelValue': [value: string] }>()

const realid = props.id + useId()
const textareaStyle = computed(() => (props.width >= 0 ? `width:${props.width}px` : ''))
</script>

<template>
  <div>
    <label v-if="label" :for="realid" class="mb2" :class="{ b: required }">
      {{ label }}
    </label>
    <textarea
      :id="realid"
      :value="modelValue"
      autofocus
      :required="required"
      :name="id"
      :placeholder="placeholder"
      :rows="rows || undefined"
      class="br2 f5 w-100 ba b--black-40 pa2 outline-0"
      :style="textareaStyle"
      @input="emit('update:modelValue', ($event.target as HTMLTextAreaElement).value)"
    ></textarea>
  </div>
</template>

<style scoped>
textarea {
  transition: all;
  transition-duration: 0.2s;
  border: 1px solid #c4cdd5;
}

textarea:focus {
  border: 1px solid #5c6ac4;
}
</style>
