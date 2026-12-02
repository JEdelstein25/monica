<script setup lang="ts">
import { ref, watch } from 'vue'
import type { Suggestion } from './search'

/**
 * A row of ContactMultiSearch (Monica 4.x's people/partials/ContactMultiItem): the contact's
 * photo or initials and name, or "No results found" for the id -1 row.
 */
const props = defineProps<{ item: Suggestion }>()

const failed = ref(false)
watch(() => props.item, () => (failed.value = false))
</script>

<template>
  <div v-if="item.id > 0 && 'route' in item" class="item-search-result pointer" :data-contact="item.id">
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
    {{ item.complete_name }}
  </div>
  <div v-else class="item-search-result item-no-results">
    <div class="avatar avatar-initials avatar-no-results">.</div>
    {{ $t('people.people_search_no_results') }}
  </div>
</template>

<style scoped>
.item-search-result {
  position: relative;
  background: transparent;
  border: 1px solid #c4cdd5;
  vertical-align: middle;
}
.item-search-result + .item-search-result {
  border-top: initial;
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
.avatar-no-results {
  color: #fdb660;
}
</style>
