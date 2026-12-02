<script setup lang="ts">
import useVuelidate from '@vuelidate/core'
import { numeric, required } from '@vuelidate/validators'
import { computed, nextTick, reactive, ref, watch, type PropType } from 'vue'
import { useShared } from '../../Composables/useShared'
import FormCheckbox from './Checkbox.vue'
import FormDate from './Date.vue'
import FormInput from './Input.vue'
import FormRadio from './Radio.vue'
import FormSelect, { type SelectOption } from './Select.vue'
import { before, today } from './validation'

/**
 * A contact's birthdate as one of four choices (unknown, approximate age, day and month, exact
 * date) plus the birthday reminder. The fields post as `birthdate`, `age`, `month`, `day`,
 * `birthdayDate` and `addReminder`, as in Monica 4.x.
 */
const props = defineProps({
  value: { type: String, default: '' },
  days: { type: Array as PropType<SelectOption[]>, default: () => [] },
  months: { type: Array as PropType<SelectOption[]>, default: () => [] },
  day: { type: Number, default: 0 },
  month: { type: Number, default: 0 },
  birthdate: { type: String, default: '' },
  age: { type: Number, default: 0 },
  reminder: { type: Boolean, default: false },
})

const { htmldir, locale } = useShared()
const dirltr = computed(() => htmldir.value === 'ltr')

const state = reactive({
  selectedDate: props.birthdate,
  selectedOption: props.value !== '' ? props.value : 'unknown',
  selectedAge: props.age as number | string,
  selectedMonth: props.month as number | string,
  selectedDay: props.day as number | string,
  hasBirthdayReminder: props.reminder,
})
let selectedOptionSave = state.selectedOption

watch(() => props.birthdate, (val) => (state.selectedDate = val))
watch(() => props.value, (val) => (state.selectedOption = val))
watch(() => props.age, (val) => (state.selectedAge = val))

const rules = computed(() => {
  switch (state.selectedOption) {
    case 'approximate':
      return { selectedAge: { required, numeric } }
    case 'exact':
      return { selectedDate: { required, before: before(today()) } }
  }
  return {}
})
const v$ = useVuelidate(rules, state)

const age = ref<InstanceType<typeof FormInput>>()
const month = ref<InstanceType<typeof FormSelect>>()
const birthday = ref<InstanceType<typeof FormDate>>()

/** Focuses the field a newly chosen option reveals, once it renders. */
function choose(option: string, field?: 'age' | 'month' | 'birthday') {
  if (field && selectedOptionSave !== option) {
    void nextTick(() => ({ age, month, birthday })[field].value?.focus())
  }
  selectedOptionSave = state.selectedOption
}

const marginClass = computed(() => [dirltr.value ? 'mr2' : 'ml2'])
</script>

<template>
  <div>
    <div class="pa4-ns ph3 pv2 bb b--gray-monica">
      <div class="mb3 mb0-ns">
        <FormRadio
          v-model="state.selectedOption"
          name="birthdate"
          value="unknown"
          dclass="flex mb3"
          :iclass="marginClass"
          @change="choose('unknown')"
        >
          <template #label>
            {{ $t('people.information_edit_unknown') }}
          </template>
        </FormRadio>
        <FormRadio
          v-model="state.selectedOption"
          name="birthdate"
          value="approximate"
          dclass="flex mb3"
          :iclass="marginClass"
          @change="choose('approximate', 'age')"
        >
          <template #label>
            {{ $t('people.information_edit_probably') }}
          </template>
          <template v-if="state.selectedOption === 'approximate'" #extra>
            <div>
              <FormInput
                id="age"
                ref="age"
                v-model="state.selectedAge"
                input-type="number"
                :width="50"
                :required="true"
                :validator="v$.selectedAge"
              />
            </div>
          </template>
        </FormRadio>
        <FormRadio
          v-model="state.selectedOption"
          name="birthdate"
          value="almost"
          dclass="flex mb3"
          :iclass="marginClass"
          @change="choose('almost', 'month')"
        >
          <template #label>
            {{ $t('people.information_edit_not_year') }}
          </template>
          <template v-if="state.selectedOption === 'almost'" #extra>
            <div class="mt2">
              <div class="flex">
                <FormSelect
                  id="month"
                  ref="month"
                  v-model="state.selectedMonth"
                  :options="months"
                  title=""
                  :class="[dirltr ? 'mr3' : '']"
                />
                <FormSelect
                  id="day"
                  v-model="state.selectedDay"
                  :options="days"
                  title=""
                  :class="[dirltr ? '' : 'mr3']"
                />
              </div>
            </div>
          </template>
        </FormRadio>
        <FormRadio
          v-model="state.selectedOption"
          name="birthdate"
          value="exact"
          dclass="flex mb3"
          :iclass="marginClass"
          @change="choose('exact', 'birthday')"
        >
          <template #label>
            {{ $t('people.information_edit_exact') }}
          </template>
          <template v-if="state.selectedOption === 'exact'" #extra>
            <div class="mt2">
              <FormDate
                id="birthdayDate"
                ref="birthday"
                v-model="state.selectedDate"
                :show-calendar-on-focus="true"
                :locale="locale"
                :label="$t('people.information_edit_birthdate_label')"
                :class="[dirltr ? 'fl' : 'fr']"
                :validator="v$.selectedDate"
              />
            </div>
          </template>
        </FormRadio>
      </div>
    </div>

    <div
      v-if="state.selectedOption === 'exact' || state.selectedOption === 'almost'"
      class="pa4-ns ph3 pv2 bb b--gray-monica"
    >
      <div class="mb2 mb0-ns">
        <FormCheckbox
          v-model="state.hasBirthdayReminder"
          name="addReminder"
          value="addReminder"
          :dclass="['flex', dirltr ? 'mr2' : 'ml2']"
        >
          <template #label>
            {{ $t('people.people_add_reminder_for_birthday') }}
          </template>
        </FormCheckbox>
      </div>
    </div>
  </div>
</template>
