<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import { onBeforeUnmount, onMounted } from 'vue'
import { trans } from '../app.i18n'

/**
 * Monica 4.x's marketing.skeleton and marketing.auth, for the sign-in and sign-up pages of
 * section #4: no header or footer, and the `marketing register` body classes the marketing
 * styles hang off.
 */
const props = withDefaults(defineProps<{ title?: string }>(), { title: '' })

const classes = ['marketing', 'register']
onMounted(() => document.body.classList.add(...classes))
onBeforeUnmount(() => document.body.classList.remove(...classes))
</script>

<template>
  <Head :title="props.title || trans('app.application_title')">
    <meta name="description" :content="trans('app.application_description')">
    <meta property="og:title" :content="trans('app.application_og_title')">
  </Head>
  <slot />
</template>
