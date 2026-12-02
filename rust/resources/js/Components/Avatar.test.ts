import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import Avatar, { type AvatarContact } from './Avatar.vue'

const contact: AvatarContact = {
  id: 12,
  hash_id: 'h:Y5LOkAdWNDqgVomKPv',
  initials: 'JD',
  complete_name: 'John Doe',
  avatar_url: 'https://example.com/john.png',
  default_avatar_color: '#b3d5fe',
}

describe('Avatar', () => {
  it('shows the photo, linking to the contact', () => {
    const wrapper = mount(Avatar, { props: { contact, imgclass: 'small' } })
    const img = wrapper.get('img')
    expect(img.attributes('src')).toBe('https://example.com/john.png')
    expect(img.attributes('alt')).toBe('JD')
    expect(img.classes()).toContain('small')
    expect(wrapper.get('a').attributes('href')).toBe('/people/h:Y5LOkAdWNDqgVomKPv')
  })

  it('falls back to the initials on their colour when the photo fails to load', async () => {
    const wrapper = mount(Avatar, { props: { contact } })
    await wrapper.get('img').trigger('error')
    expect(wrapper.find('img').exists()).toBe(false)
    const initials = wrapper.get('span.avatar-padding')
    expect(initials.text()).toBe('JD')
    expect(initials.attributes('style')).toContain('background-color: rgb(179, 213, 254)')

    // A new photo gets another try.
    await wrapper.setProps({ contact: { ...contact, avatar_url: 'https://example.com/new.png' } })
    expect(wrapper.get('img').attributes('src')).toBe('https://example.com/new.png')
  })

  it('reads the API resource shape and shows initials when there is no photo', () => {
    const wrapper = mount(Avatar, {
      props: {
        contact: {
          id: 4,
          initials: 'AL',
          complete_name: 'Ada Lovelace',
          information: { avatar: { url: null, default_avatar_color: '#ff0000' } },
        },
        clickable: false,
      },
    })
    expect(wrapper.find('img').exists()).toBe(false)
    expect(wrapper.find('a').exists()).toBe(false)
    expect(wrapper.get('span.avatar-padding').attributes('style')).toContain('background-color: rgb(255, 0, 0)')
  })

  it('shows the name in a tooltip', async () => {
    const wrapper = mount(Avatar, { props: { contact }, attachTo: document.body })
    await wrapper.get('img').trigger('mouseenter')
    expect(document.querySelector('[role="tooltip"]')?.textContent).toBe('John Doe')
    wrapper.unmount()
    expect(document.querySelector('[role="tooltip"]')).toBeNull()
  })
})
