export type NotificationType = 'success' | 'error' | 'warn' | 'info'

export interface NotifyOptions {
  /** The `<Notifications group>` that shows it; '' is the group of outlets without one. */
  group?: string
  title?: string
  text?: string
  type?: NotificationType
  /** Milliseconds before it goes away, overriding the outlet's; a negative value keeps it. */
  duration?: number
}

export interface Notification {
  id: number
  group: string
  title: string
  text: string
  type: NotificationType
  duration: number | undefined
}

type Listener = (notification: Notification) => void

const listeners = new Set<Listener>()
let nextId = 0

/**
 * Shows a notification in every mounted `<Notifications>` of its group, replacing
 * vue-notification's `this.$notify(...)`. As there, nothing shows when no outlet of that group is
 * mounted.
 */
export function notify(options: NotifyOptions): number {
  const notification: Notification = {
    id: ++nextId,
    group: options.group ?? '',
    title: options.title ?? '',
    text: options.text ?? '',
    type: options.type ?? 'info',
    duration: options.duration,
  }
  listeners.forEach((listener) => listener(notification))
  return notification.id
}

/** Used by Notifications.vue to receive what `notify` sends; returns the unsubscribe function. */
export function listen(listener: Listener): () => void {
  listeners.add(listener)
  return () => listeners.delete(listener)
}
