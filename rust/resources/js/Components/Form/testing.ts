import useVuelidate, { type ValidationRuleCollection } from '@vuelidate/core'
import { mount } from '@vue/test-utils'
import { defineComponent, h, reactive, type Component } from 'vue'
import { i18n } from '../../app.i18n'

/** Mounts `component` with the app's translations. */
export function mountForm(component: Component, options: { props?: Record<string, unknown>; slots?: Record<string, string>; attachTo?: Element } = {}) {
  return mount(component, { ...options, global: { plugins: [i18n] } })
}

/**
 * Mounts `component` bound with v-model to a field that has @vuelidate/core 2 `rules`, the way a
 * page passes `v$.value.field` as `validator`. `state.field` is the model.
 */
export function mountValidated(
  component: Component,
  rules: ValidationRuleCollection,
  initial: unknown,
  props: Record<string, unknown> = {},
) {
  const state = reactive({ field: initial })
  let v$!: ReturnType<typeof useVuelidate>
  const wrapper = mountForm(
    defineComponent(() => {
      v$ = useVuelidate({ field: rules }, state)
      return () =>
        h(component, {
          ...props,
          modelValue: state.field,
          'onUpdate:modelValue': (value: unknown) => (state.field = value),
          validator: v$.value.field,
        })
    }),
  )
  return { wrapper, state, v$: () => v$.value }
}
