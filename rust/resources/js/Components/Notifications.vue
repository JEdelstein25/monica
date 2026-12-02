<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import { listen, type Notification } from './notify'

/**
 * Where `notify({ group })` shows its notifications, replacing vue-notification's
 * `<notifications group position width duration>`. A click dismisses one.
 */
const props = withDefaults(
  defineProps<{
    group?: string
    /** Vertical then horizontal, as vue-notification took it: `top right`, `bottom center`. */
    position?: string
    width?: number | string
    /** Milliseconds each notification stays; a negative value keeps it until clicked. */
    duration?: number
  }>(),
  { group: '', position: 'top right', width: 300, duration: 3000 },
)

const position = computed(() => {
  const words = props.position.split(/\s+/)
  return {
    vertical: words.includes('bottom') ? 'bottom' : 'top',
    horizontal: words.includes('left')
      ? 'left'
      : words.includes('center') || words.includes('middle')
        ? 'center'
        : 'right',
  }
})

const items = ref<Notification[]>([])
const timers = new Map<number, ReturnType<typeof setTimeout>>()

function dismiss(id: number) {
  clearTimeout(timers.get(id))
  timers.delete(id)
  items.value = items.value.filter((item) => item.id !== id)
}

const stop = listen((notification) => {
  if (notification.group !== props.group) {
    return
  }
  // Newest nearest the edge the outlet sits on, as vue-notification stacked them.
  items.value = position.value.vertical === 'top' ? [notification, ...items.value] : [...items.value, notification]
  const duration = notification.duration ?? props.duration
  if (duration >= 0) {
    timers.set(notification.id, setTimeout(() => dismiss(notification.id), duration))
  }
})

onBeforeUnmount(() => {
  stop()
  timers.forEach(clearTimeout)
  timers.clear()
})

const style = computed(() => ({
  width: typeof props.width === 'number' ? `${props.width}px` : props.width,
}))
</script>

<template>
  <div
    :class="[
      'monica-notifications',
      `monica-notifications--${position.vertical}`,
      `monica-notifications--${position.horizontal}`,
    ]"
    :style="style"
    aria-live="polite"
  >
    <TransitionGroup name="monica-notification">
      <div
        v-for="item in items"
        :key="item.id"
        :class="['monica-notification', `monica-notification--${item.type}`]"
        :role="item.type === 'error' ? 'alert' : 'status'"
        @click="dismiss(item.id)"
      >
        <div v-if="item.title" class="monica-notification__title">
          {{ item.title }}
        </div>
        <div v-if="item.text" class="monica-notification__content">
          {{ item.text }}
        </div>
      </div>
    </TransitionGroup>
  </div>
</template>

<style scoped>
.monica-notifications {
  position: fixed;
  z-index: 9200;
  display: block;
  max-width: 100%;
}

.monica-notifications--top {
  top: 0;
}

.monica-notifications--bottom {
  bottom: 0;
}

.monica-notifications--left {
  left: 0;
}

.monica-notifications--right {
  right: 0;
}

.monica-notifications--center {
  left: 50%;
  transform: translateX(-50%);
}

/* vue-notification's default theme. */
.monica-notification {
  margin: 0 5px 5px;
  padding: 10px;
  font-size: 12px;
  color: #fff;
  background: #44a4fc;
  border-left: 5px solid #187fe7;
  cursor: pointer;
}

.monica-notification--success {
  background: #68cd86;
  border-left-color: #42a85f;
}

.monica-notification--warn {
  background: #ffb648;
  border-left-color: #f48a06;
}

.monica-notification--error {
  background: #e54d42;
  border-left-color: #b82e24;
}

.monica-notification__title {
  font-weight: 600;
}

.monica-notification-enter-active,
.monica-notification-leave-active {
  transition: opacity 0.3s ease;
}

.monica-notification-enter-from,
.monica-notification-leave-to {
  opacity: 0;
}
</style>
