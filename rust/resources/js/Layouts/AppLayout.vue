<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import { ref, watch } from 'vue'
import ErrorAlert from '../Components/ErrorAlert.vue'
import Notifications from '../Components/Notifications.vue'
import { trans } from '../app.i18n'
import { useShared } from '../Composables/useShared'
import AppFooter from './AppFooter.vue'
import AppHeader from './AppHeader.vue'

/**
 * Monica 4.x's layouts.skeleton for signed-in pages: the header, the subscription banner slot,
 * the `success` flash (partials/notification), validation errors (partials/errors), the page,
 * and the footer.
 *
 * Slots: `search` replaces the header's contact search, `banner` holds the subscription-payment
 * notice (section #10), and the default slot is the page. `bare` hides the header and footer, as
 * 4.x did on settings.subscriptions.confirm. `showErrors` shows the page's validation errors
 * above it, as the pages that included partials/errors did.
 */
const props = withDefaults(defineProps<{ title?: string; bare?: boolean; showErrors?: boolean }>(), {
  title: '',
  bare: false,
  showErrors: false,
})

const { flash, errors } = useShared()

// partials/notification: shown on the page the flash arrives with, then gone after 4 seconds.
const success = ref<string | null>(null)
let timer: ReturnType<typeof setTimeout> | undefined
watch(
  () => flash.value.success,
  (message) => {
    clearTimeout(timer)
    success.value = message
    if (message) {
      timer = setTimeout(() => (success.value = null), 4000)
    }
  },
  { immediate: true },
)
</script>

<template>
  <Head :title="props.title || trans('app.application_title')" />
  <!-- The body's flex column, which 4.x's #app and footer were the children of. -->
  <div class="min-vh-100 flex flex-column">
  <div class="flex-grow-1">
    <template v-if="!bare">
      <AppHeader>
        <template v-if="$slots.search" #search>
          <slot name="search" />
        </template>
      </AppHeader>
      <slot name="banner" />
    </template>

    <div v-if="success" class="alert alert-success" role="status">
      {{ success }}
    </div>
    <ErrorAlert v-if="showErrors" :errors="errors" />

    <slot />
  </div>
  <AppFooter v-if="!bare" />
  </div>
  <Notifications group="main" position="bottom right" />
</template>
