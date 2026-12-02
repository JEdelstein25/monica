import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { nextTick } from 'vue'
import DataTable, { type Column } from './DataTable.vue'

interface Person {
  id: number
  name: string
  age: number | null
  city: { name: string }
}

const people: Person[] = [
  { id: 1, name: 'zoë', age: 10, city: { name: 'Paris' } },
  { id: 2, name: 'Adam', age: 9, city: { name: 'Oslo' } },
  { id: 3, name: 'item 10', age: null, city: { name: 'Lima' } },
  { id: 4, name: 'item 9', age: 100, city: { name: 'Rome' } },
  { id: 5, name: 'Émile', age: 35, city: { name: 'Kyiv' } },
]

const columns: Column<Person>[] = [
  { label: 'Name', field: 'name' },
  { label: 'Age', field: 'age' },
  { label: 'City', field: 'city.name', sortable: false },
]

function mountTable(props: Record<string, unknown> = {}) {
  const wrapper = mount(DataTable<Person>, {
    props: {
      columns,
      rows: people,
      ...props,
      'onUpdate:page': (page: number) => wrapper.setProps({ page }),
      'onUpdate:perPage': (perPage: number) => wrapper.setProps({ perPage }),
      'onUpdate:sort': (sort: unknown) => wrapper.setProps({ sort } as never),
    },
  })
  return wrapper
}

const column = (wrapper: ReturnType<typeof mountTable>, index: number) =>
  wrapper.findAll('tbody tr').map((row) => row.findAll('td')[index].text())

describe('DataTable', () => {
  it('sorts by a column, toggling the direction, with empty values last both ways', async () => {
    const wrapper = mountTable()
    expect(column(wrapper, 0)).toEqual(['zoë', 'Adam', 'item 10', 'item 9', 'Émile'])

    const [name, age, city] = wrapper.findAll('th')
    expect(city.find('button').exists()).toBe(false)
    expect(age.attributes('aria-sort')).toBe('none')

    await age.get('button').trigger('click')
    expect(column(wrapper, 1)).toEqual(['9', '10', '35', '100', ''])
    expect(age.attributes('aria-sort')).toBe('ascending')

    await age.get('button').trigger('click')
    expect(column(wrapper, 1)).toEqual(['100', '35', '10', '9', ''])
    expect(age.attributes('aria-sort')).toBe('descending')

    // Case and accents do not split the order, and "item 9" comes before "item 10".
    await name.get('button').trigger('click')
    expect(column(wrapper, 0)).toEqual(['Adam', 'Émile', 'item 9', 'item 10', 'zoë'])
    expect(age.attributes('aria-sort')).toBe('none')
  })

  it('pages the rows and resets to the first page when the page size changes', async () => {
    const wrapper = mountTable({ paginate: true, perPage: 2, perPageOptions: [2, 4, -1] })
    const prev = () => wrapper.get('.data-table__prev')
    const next = () => wrapper.get('.data-table__next')

    expect(column(wrapper, 0)).toEqual(['zoë', 'Adam'])
    expect(wrapper.get('.data-table__range').text()).toBe('1 - 2 of 5')
    expect(prev().attributes('disabled')).toBeDefined()

    await next().trigger('click')
    expect(column(wrapper, 0)).toEqual(['item 10', 'item 9'])
    expect(wrapper.get('.data-table__range').text()).toBe('3 - 4 of 5')

    await next().trigger('click')
    expect(column(wrapper, 0)).toEqual(['Émile'])
    expect(wrapper.get('.data-table__page').text()).toBe('Page 3 of 3')
    expect(next().attributes('disabled')).toBeDefined()

    // Sorting goes back to page 1 and pages the sorted rows.
    await wrapper.findAll('th')[1].get('button').trigger('click')
    expect(column(wrapper, 1)).toEqual(['9', '10'])

    await next().trigger('click')
    await wrapper.get('select').setValue('-1')
    expect(wrapper.emitted('update:page')!.at(-1)).toEqual([1])
    expect(column(wrapper, 1)).toEqual(['9', '10', '35', '100', ''])
    expect(wrapper.get('option[value="-1"]').text()).toBe('All')
  })

  it('moves back to the last page when rows go away', async () => {
    const wrapper = mountTable({ paginate: true, perPage: 2, page: 3 })
    expect(column(wrapper, 0)).toEqual(['Émile'])
    await wrapper.setProps({ rows: people.slice(0, 3) })
    await nextTick()
    expect(wrapper.emitted('update:page')!.at(-1)).toEqual([2])
    expect(column(wrapper, 0)).toEqual(['item 10'])
  })

  it('leaves sorting and paging to the caller in remote mode', async () => {
    const wrapper = mountTable({ mode: 'remote', paginate: true, perPage: 2, totalRows: 41, rows: people.slice(0, 2) })
    expect(wrapper.get('.data-table__range').text()).toBe('1 - 2 of 41')
    expect(wrapper.get('.data-table__page').text()).toBe('Page 1 of 21')

    await wrapper.findAll('th')[0].get('button').trigger('click')
    expect(wrapper.emitted('update:sort')).toEqual([[{ field: 'name', type: 'asc' }]])
    expect(column(wrapper, 0)).toEqual(['zoë', 'Adam'])

    await wrapper.get('.data-table__next').trigger('click')
    expect(wrapper.emitted('update:page')!.at(-1)).toEqual([2])
    expect(column(wrapper, 0)).toEqual(['zoë', 'Adam'])
  })

  it('renders cells through the cell slot and reports row clicks', async () => {
    const wrapper = mount(DataTable<Person>, {
      props: { columns, rows: people.slice(0, 2), paginate: true, perPage: 1, page: 2 },
      slots: {
        cell: `<template #cell="{ row, column, formatted }">
          <b v-if="column.field === 'name'">{{ row.id }}:{{ formatted }}</b>
          <template v-else>{{ formatted }}</template>
        </template>`,
      },
    })
    expect(wrapper.get('b').text()).toBe('2:Adam')
    await wrapper.get('tbody tr').trigger('click')
    expect(wrapper.emitted('row-click')).toEqual([[people[1], 1]])
  })

  it('shows the empty state', () => {
    const wrapper = mountTable({ rows: [] })
    expect(wrapper.get('.data-table__empty').text()).toBe('No results found')
  })
})
