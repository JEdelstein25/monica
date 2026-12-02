<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { vTooltip } from './directives'

/** The contact fields Monica's API and pages send for an avatar. */
export interface AvatarContact {
  id: number | string
  hash_id?: string
  initials: string
  complete_name: string
  avatar_url?: string | null
  default_avatar_color?: string
  /** The API's contact resource nests the avatar here. */
  information?: { avatar: { url: string | null; default_avatar_color: string } }
}

/**
 * Monica 4.x's partials/Avatar and Avatar.img in one: the contact's photo, or their initials on
 * their colour when there is no photo or it fails to load, linking to the contact unless
 * `clickable` is false.
 */
const props = withDefaults(
  defineProps<{
    contact: AvatarContact
    clickable?: boolean
    imgclass?: string
  }>(),
  { clickable: true, imgclass: '' },
)

const url = computed(() => props.contact.information?.avatar.url ?? props.contact.avatar_url ?? '')
const color = computed(
  () => props.contact.information?.avatar.default_avatar_color ?? props.contact.default_avatar_color ?? '',
)
const href = computed(() => `/people/${props.contact.hash_id || props.contact.id}`)

const failed = ref(false)
watch(url, () => {
  failed.value = false
})
</script>

<template>
  <div class="avatars">
    <component :is="clickable ? 'a' : 'span'" :href="clickable ? href : undefined">
      <img
        v-if="url && !failed"
        v-tooltip.bottom="contact.complete_name"
        :class="['br4 h3 w3 dib tc', imgclass]"
        :alt="contact.initials"
        :src="url"
        @error="failed = true"
      />
      <span
        v-else
        v-tooltip.bottom="contact.complete_name"
        :class="['br4 h3 w3 dib tc', 'white f3 avatar-padding', imgclass]"
        :style="{ backgroundColor: color }"
      >
        {{ contact.initials }}
      </span>
    </component>
  </div>
</template>

<style scoped>
.avatar-padding {
  padding-top: 19%;
}
</style>
