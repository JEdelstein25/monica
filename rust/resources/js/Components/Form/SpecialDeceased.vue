<script setup lang="ts">
import useVuelidate from '@vuelidate/core'
import { required } from '@vuelidate/validators'
import { computed, nextTick, reactive, ref, watch } from 'vue'
import { useShared } from '../../Composables/useShared'
import FormCheckbox from './Checkbox.vue'
import FormDate from './Date.vue'
import { before, today } from './validation'

/**
 * Whether a contact is deceased, and when. The fields post as `is_deceased`,
 * `is_deceased_date_known`, `deceased_date` and `add_reminder_deceased`, as in Monica 4.x.
 */
const props = defineProps({
  value: { type: Boolean, default: false },
  date: { type: String, default: '' },
  reminder: { type: Boolean, default: false },
})

const { htmldir, locale } = useShared()
const dirltr = computed(() => htmldir.value === 'ltr')

const state = reactive({
  deceased: props.value,
  dateKnown: props.date !== '',
  selectedDate: props.date,
  // Monica 4.x bound this with `:model`, which the checkbox ignored, so it always started
  // unchecked; it now starts from `reminder`.
  addReminder: props.reminder,
})

watch(() => props.value, (val) => (state.deceased = val))
watch(() => props.date, (val) => (state.selectedDate = val))

const v$ = useVuelidate({ selectedDate: { required, before: before(today()) } }, state)

const deceasedDate = ref<InstanceType<typeof FormDate>>()

function focusDate(known: unknown) {
  if (known) {
    void nextTick(() => deceasedDate.value?.focus())
  }
}
</script>

<template>
  <div class="pa4-ns ph3 pv2 bb b--gray-monica">
    <div class="mb3 mb0-ns">
      <FormCheckbox v-model="state.deceased" name="is_deceased" :value="true" dclass="flex mb2">
        <template #label>
          {{ $t('people.deceased_mark_person_deceased') }}
        </template>
      </FormCheckbox>
      <div v-show="state.deceased" :class="[dirltr ? 'ml4' : 'mr4']">
        <FormCheckbox
          v-model="state.dateKnown"
          name="is_deceased_date_known"
          :value="true"
          dclass="flex mb1"
          @change="focusDate"
        >
          <template #label>
            {{ $t('people.deceased_know_date') }}
          </template>
        </FormCheckbox>
        <div v-show="state.dateKnown" :class="[dirltr ? 'ml4' : 'mr4']">
          <FormDate
            id="deceased_date"
            ref="deceasedDate"
            v-model="state.selectedDate"
            :label="$t('people.deceased_date_label')"
            :show-calendar-on-focus="true"
            :locale="locale"
            :validator="v$.selectedDate"
          />
          <div v-show="state.selectedDate !== ''" class="mt2">
            <FormCheckbox v-model="state.addReminder" name="add_reminder_deceased" :value="true">
              {{ $t('people.deceased_add_reminder') }}
            </FormCheckbox>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
