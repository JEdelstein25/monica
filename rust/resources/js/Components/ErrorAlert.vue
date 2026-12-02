<script setup lang="ts">
import { computed } from 'vue'
import { trans } from '../app.i18n'

/** Monica's API error body: `{ error_code, message }`, where message can be a list. */
interface ApiError {
  error_code: number | string
  message: string | string[]
}

type FieldErrors = Record<string, string | string[]>

/**
 * Monica 4.x's partials/Error, renamed so it does not shadow the global `Error`. It shows the
 * shapes 4.x's components passed it, plus Inertia's `errors` prop:
 * - `[{ error_code, message }]`, an API error;
 * - `[message, { field: [lines] }]`, a Laravel validation response as 4.x unpacked it;
 * - `{ message, errors: { field: [lines] } }`, the same response unpacked;
 * - `{ field: line }`, the errors Inertia shares with a page.
 */
const props = withDefaults(
  defineProps<{
    errors?: unknown[] | Record<string, unknown>
  }>(),
  { errors: () => [] },
)

/** Laravel's generic validation message, which 4.x hid in favour of the field lines. */
const GENERIC_MESSAGE = 'The given data was invalid.'

const flatten = (fields: FieldErrors) => Object.values(fields).flatMap((lines) => lines)

const isObject = (value: unknown): value is Record<string, any> =>
  typeof value === 'object' && value !== null

const shown = computed((): { message: string; lines: string[] } | null => {
  const errors = props.errors
  if (Array.isArray(errors)) {
    if (errors.length === 0) {
      return null
    }
    const [first, second] = errors
    if (isObject(first) && first.error_code !== undefined) {
      const { message } = first as ApiError
      return Array.isArray(message) ? { message: '', lines: message } : { message, lines: [] }
    }
    return {
      message: first === GENERIC_MESSAGE ? '' : String(first ?? ''),
      lines: isObject(second) ? flatten(second as FieldErrors) : [],
    }
  }
  if (isObject(errors.errors) && typeof errors.message === 'string') {
    return {
      message: errors.message === GENERIC_MESSAGE ? '' : errors.message,
      lines: flatten(errors.errors as FieldErrors),
    }
  }
  const lines = flatten(errors as FieldErrors)
  return lines.length > 0 ? { message: '', lines } : null
})
</script>

<template>
  <div v-if="shown" class="alert alert-danger">
    <p>{{ trans('app.error_title') }}</p>
    <p v-if="shown.message">
      {{ shown.message }}
    </p>
    <ul v-if="shown.lines.length > 0">
      <li v-for="(line, index) in shown.lines" :key="index">
        ▪️ {{ line }}
      </li>
    </ul>
  </div>
</template>
