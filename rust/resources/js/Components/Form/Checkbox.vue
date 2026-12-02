<script setup lang="ts">
import PInput from './PInput.vue'

// PInput as a checkbox; every prop, v-model, event and slot passes through.
defineOptions({ inheritAttrs: false })
</script>

<template>
  <PInput v-bind="$attrs" type="checkbox">
    <template v-for="(_, slot) in $slots" #[slot]>
      <slot :name="slot"></slot>
    </template>
  </PInput>
</template>
