<script setup lang="ts">
import { Head } from '@inertiajs/vue3'

/**
 * Monica 4.x's errors::layout: a centred title (the `message` slot, or `message`) above the
 * default slot, without the app's header or footer.
 */
withDefaults(defineProps<{ title?: string; message?: string }>(), { title: '', message: '' })
</script>

<template>
  <Head :title="title" />
  <div class="error-layout">
    <div class="error-layout__content">
      <div class="error-layout__title">
        <slot name="message">{{ message }}</slot>
      </div>
      <div>
        <slot />
      </div>
    </div>
  </div>
</template>

<style scoped>
.error-layout {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 100vh;
  width: 100%;
  color: #999;
  font-weight: 100;
  font-family: "Lato Light", -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Oxygen-Sans, Ubuntu, Cantarell, "Helvetica Neue", sans-serif;
  text-align: center;
}

.error-layout__title {
  font-size: 72px;
  margin-bottom: 40px;
  font-weight: bold;
}
</style>
