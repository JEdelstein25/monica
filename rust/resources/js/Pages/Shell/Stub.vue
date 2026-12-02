<script setup lang="ts">
import AppLayout from '../../Layouts/AppLayout.vue'
import { trans } from '../../app.i18n'
import { useShared } from '../../Composables/useShared'

/** A page with nothing but the layout, for checking the shell until feature pages exist. */
const { user, locale } = useShared()
</script>

<template>
  <AppLayout>
    <div class="ph3 ph5-ns pv4 mw9 center">
      <h1 class="f3 normal">{{ trans('app.main_nav_dashboard') }}</h1>
      <p data-cy="stub-user">{{ user?.name ?? 'Guest' }} · {{ locale }}</p>
    </div>
  </AppLayout>
</template>
