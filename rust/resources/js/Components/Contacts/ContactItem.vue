<script setup lang="ts">
import { ref, watch } from 'vue'
import type { Suggestion } from './search'

/**
 * A row of the header search (Monica 4.x's people/partials/ContactItem): the contact's photo or
 * initials and name, linking to the contact, or "Add new person" for the id -1 row.
 */
const props = withDefaults(defineProps<{ item: Suggestion; withName?: boolean }>(), { withName: true })

const failed = ref(false)
watch(() => props.item, () => (failed.value = false))
</script>

<template>
  <div v-if="item.id > 0 && 'route' in item" class="item-search-result" :data-contact="item.id">
    <a :href="item.route">
      <img
        v-if="item.information.avatar.url && !failed"
        class="avatar"
        :src="item.information.avatar.url"
        :alt="item.complete_name"
        @error="failed = true"
      />
      <div v-else class="avatar avatar-initials" :style="{ backgroundColor: item.information.avatar.default_avatar_color }">
        {{ item.initials }}
      </div>
      <template v-if="withName">{{ item.complete_name }}</template>
    </a>
  </div>
  <div v-else class="item-search-result item-add-new">
    <div class="avatar avatar-initials avatar-new">+</div>
    {{ $t('people.people_add_new') }}
  </div>
</template>

<style scoped>
.item-search-result {
  position: relative;
  background: transparent;
}
.item-search-result a {
  color: inherit;
  text-decoration: none;
  vertical-align: middle;
  background: transparent;
  display: block;
}
.avatar {
  border-radius: 3px;
  display: inline-block;
  height: 36px;
  margin: 10px;
  width: 36px;
  vertical-align: middle;
}
.avatar-initials {
  text-align: center;
  padding-top: 6px;
  font-size: 15px;
  color: #fff;
}
.avatar-new {
  background-color: #fdb660;
}
</style>
