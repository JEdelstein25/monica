<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { trans } from '../app.i18n'
import { vCyName } from './directives'
import Modal from './Modal.vue'

/**
 * Monica 4.x's partials/Confirm: a link (the default slot) that asks `message` in a modal and
 * emits `confirm` when the user confirms and `cancel` otherwise. Code can also ask directly:
 * `await confirm.value.ask()` resolves true on Confirm and false on Cancel, Escape, the close
 * button or a click on the overlay.
 */
const props = withDefaults(
  defineProps<{
    /** Names the confirm button for tests: `cy-name="confirm-<name>"`. */
    name?: string
    title?: string
    message?: string
    linkClass?: string | string[]
  }>(),
  { name: '', title: '', message: '', linkClass: '' },
)

const emit = defineEmits<{ confirm: []; cancel: [] }>()

const open = ref(false)
let settle: ((confirmed: boolean) => void) | null = null

const linkClasses = computed(() => (props.linkClass === '' ? 'pointer' : props.linkClass))

function ask(): Promise<boolean> {
  settle?.(false)
  open.value = true
  return new Promise((resolve) => {
    settle = resolve
  })
}

function answer(confirmed: boolean) {
  const resolve = settle
  settle = null
  open.value = false
  resolve?.(confirmed)
}

// Escape, the close button and the overlay close the modal without an answer.
watch(open, (isOpen) => {
  if (!isOpen) {
    answer(false)
  }
})

async function onClick() {
  if (await ask()) {
    emit('confirm')
  } else {
    emit('cancel')
  }
}

defineExpose({ ask })
</script>

<template>
  <div class="di">
    <a :class="linkClasses" :title="title" href="" @click.prevent="onClick">
      <slot />
    </a>

    <Modal v-model="open">
      <div>
        {{ message }}
      </div>

      <template #button>
        <div class="flex-ns justify-between">
          <a class="btn mt2" href="" @click.prevent="answer(false)">
            {{ trans('app.cancel') }}
          </a>
          <button
            v-cy-name="'confirm-' + name"
            type="button"
            class="btn btn-primary w-auto-ns w100 mt2 pb0-ns"
            @click="answer(true)"
          >
            {{ trans('app.confirm') }}
          </button>
        </div>
      </template>
    </Modal>
  </div>
</template>
