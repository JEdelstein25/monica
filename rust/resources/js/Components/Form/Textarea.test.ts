import { describe, expect, it } from 'vitest'
import Textarea from './Textarea.vue'
import { mountValidated } from './testing'

describe('Textarea', () => {
  it('binds v-model, follows model changes, and labels the field', async () => {
    const { wrapper, state } = mountValidated(Textarea, {}, 'Met at work', { id: 'description', label: 'How', rows: 3 })
    const textarea = wrapper.get('textarea')
    expect(textarea.attributes()).toMatchObject({ name: 'description', rows: '3', required: '' })
    expect(wrapper.get('label').attributes('for')).toBe(textarea.attributes('id'))
    expect(wrapper.get('label').classes()).toContain('b')
    expect(textarea.element.value).toBe('Met at work')
    await textarea.setValue('Met at school')
    expect(state.field).toBe('Met at school')
    state.field = 'Reset'
    await wrapper.vm.$nextTick()
    expect(textarea.element.value).toBe('Reset')
  })
})
