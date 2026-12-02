<script lang="ts">
// The open modals, newest last: Escape closes only the top one, and the page stops scrolling
// while any is open.
const openModals: symbol[] = []
</script>

<script setup lang="ts">
import { nextTick, onBeforeUnmount, ref, useId, watch } from 'vue'
import { trans } from '../app.i18n'

/**
 * A dialog replacing sweet-modal-vue. Callers open it with `v-model` or, as Monica 4.x did,
 * through a template ref: `modal.value.open()` and `modal.value.close()`. The default slot is
 * the body and the `button` slot the actions row, as in sweet-modal.
 */
const props = withDefaults(
  defineProps<{
    title?: string
    /** Escape and clicks on the overlay leave the modal open; only the code closes it. */
    blocking?: boolean
    hideCloseButton?: boolean
    width?: string
    overlayTheme?: 'light' | 'dark'
  }>(),
  { title: '', blocking: false, hideCloseButton: false, width: '', overlayTheme: 'light' },
)

const visible = defineModel<boolean>({ default: false })
const emit = defineEmits<{ open: []; close: [] }>()

defineOptions({ inheritAttrs: false })

const id = Symbol('modal')
const titleId = useId()
const box = ref<HTMLElement | null>(null)
let returnFocus: HTMLElement | null = null

function open() {
  visible.value = true
}

function close() {
  visible.value = false
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape' && openModals.at(-1) === id && !props.blocking) {
    event.stopPropagation()
    close()
  }
}

function onOverlayClick() {
  if (!props.blocking) {
    close()
  }
}

function release() {
  const index = openModals.indexOf(id)
  if (index < 0) {
    return
  }
  openModals.splice(index, 1)
  document.removeEventListener('keydown', onKeydown)
  if (openModals.length === 0) {
    document.body.style.removeProperty('overflow')
  }
}

watch(
  visible,
  async (isOpen) => {
    if (isOpen) {
      returnFocus = document.activeElement as HTMLElement | null
      openModals.push(id)
      document.addEventListener('keydown', onKeydown)
      document.body.style.overflow = 'hidden'
      emit('open')
      await nextTick()
      box.value?.focus()
    } else if (openModals.includes(id)) {
      release()
      emit('close')
      returnFocus?.focus()
      returnFocus = null
    }
  },
  { immediate: true },
)

onBeforeUnmount(release)

defineExpose({ open, close })
</script>

<template>
  <Teleport to="body">
    <Transition name="modal-fade">
      <div
        v-if="visible"
        :class="['monica-modal-overlay', `monica-modal-overlay--${overlayTheme}`]"
        @click.self="onOverlayClick"
      >
        <div
          ref="box"
          v-bind="$attrs"
          class="monica-modal"
          role="dialog"
          aria-modal="true"
          :aria-labelledby="title || $slots.title ? titleId : undefined"
          tabindex="-1"
          :style="width ? { width } : undefined"
        >
          <div v-if="title || $slots.title || !hideCloseButton" class="monica-modal__header">
            <h2 :id="titleId" class="monica-modal__title">
              <slot name="title">{{ title }}</slot>
            </h2>
            <button
              v-if="!hideCloseButton"
              type="button"
              class="monica-modal__close"
              :aria-label="trans('app.close')"
              @click="close"
            >
              &times;
            </button>
          </div>
          <div class="monica-modal__content">
            <slot />
          </div>
          <div v-if="$slots.button" class="monica-modal__buttons">
            <slot name="button" />
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.monica-modal-overlay {
  position: fixed;
  inset: 0;
  z-index: 9001;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 16px;
  background: rgba(255, 255, 255, 0.9);
}

.monica-modal-overlay--dark {
  background: rgba(0, 0, 0, 0.6);
}

.monica-modal {
  position: relative;
  width: 640px;
  max-width: 100%;
  max-height: 100%;
  overflow: auto;
  background: #fff;
  border-radius: 2px;
  box-shadow: 0 8px 46px rgba(0, 0, 0, 0.08), 0 2px 6px rgba(0, 0, 0, 0.03);
  text-align: start;
  outline: none;
}

.monica-modal__header {
  display: flex;
  align-items: center;
  min-height: 64px;
  padding: 0 32px;
  border-bottom: 1px solid #eaeaea;
}

.monica-modal__title {
  flex: 1;
  margin: 0;
  font-size: 20px;
  font-weight: 500;
}

.monica-modal__close {
  border: 0;
  background: none;
  font-size: 30px;
  line-height: 1;
  color: #666;
  cursor: pointer;
}

.monica-modal__content {
  padding: 24px 32px;
}

.monica-modal__buttons {
  padding: 12px 32px 24px;
}

.modal-fade-enter-active,
.modal-fade-leave-active {
  transition: opacity 0.2s ease;
}

.modal-fade-enter-from,
.modal-fade-leave-to {
  opacity: 0;
}
</style>
