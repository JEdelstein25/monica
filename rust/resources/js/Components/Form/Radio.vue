<script setup lang="ts">
import PInput from './PInput.vue'

// PInput as a radio; every prop, v-model, event and slot passes through.
defineOptions({ inheritAttrs: false })
</script>

<template>
  <PInput v-bind="$attrs" type="radio">
    <template v-for="(_, slot) in $slots" #[slot]>
      <slot :name="slot"></slot>
    </template>
  </PInput>
</template>
