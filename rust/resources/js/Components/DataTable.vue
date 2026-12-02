<script setup lang="ts" generic="Row extends Record<string, any>">
import { computed, watch } from 'vue'
import { trans } from '../app.i18n'

/**
 * A table with sorting and paging, replacing vue-good-table. In `local` mode it sorts and pages
 * `rows` itself; in `remote` mode `rows` is the current page, `totalRows` counts them all, and the
 * caller fetches again when `page`, `perPage` or `sort` change (all three are `v-model`s). Cells
 * render through the `cell` slot, which replaces vue-good-table's `table-row` slot.
 */
export interface Column<R> {
  label: string
  /** The row key to show, or a dot path such as `contact.name`. */
  field: string
  sortable?: boolean
  width?: string
  thClass?: string
  tdClass?: string
  formatFn?: (value: any, row: R) => string
}

export interface Sort {
  field: string
  type: 'asc' | 'desc'
}

const props = withDefaults(
  defineProps<{
    columns: Column<Row>[]
    rows: Row[]
    mode?: 'local' | 'remote'
    totalRows?: number
    /** Sort when a column header is clicked; a column can opt out with `sortable: false`. */
    sortable?: boolean
    paginate?: boolean
    /** The rows-per-page choices; -1 is "All". */
    perPageOptions?: number[]
    tableClass?: string
    rowClass?: (row: Row) => string | string[] | undefined
    rowKey?: string
  }>(),
  {
    mode: 'local',
    totalRows: 0,
    sortable: true,
    paginate: false,
    perPageOptions: () => [10, 20, 30, 40, 50],
    tableClass: 'vgt-table',
    rowClass: undefined,
    rowKey: 'id',
  },
)

const page = defineModel<number>('page', { default: 1 })
const perPage = defineModel<number>('perPage', { default: 10 })
const sort = defineModel<Sort | null>('sort', { default: null })

const emit = defineEmits<{ 'row-click': [row: Row, index: number] }>()

const valueOf = (row: Row, field: string): any =>
  field.split('.').reduce<any>((value, key) => value?.[key], row)

function formatted(row: Row, column: Column<Row>): string {
  const value = valueOf(row, column.field)
  return column.formatFn ? column.formatFn(value, row) : (value ?? '').toString()
}

const isSortable = (column: Column<Row>) => props.sortable && column.sortable !== false

const isEmpty = (value: any) => value === null || value === undefined || value === ''

/** Numbers by value, everything else in locale order with digits compared as numbers. */
function compare(a: any, b: any): number {
  if (typeof a === 'number' && typeof b === 'number') {
    return a - b
  }
  return String(a).localeCompare(String(b), undefined, { numeric: true, sensitivity: 'base' })
}

function toggleSort(column: Column<Row>) {
  if (!isSortable(column)) {
    return
  }
  const type = sort.value?.field === column.field && sort.value.type === 'asc' ? 'desc' : 'asc'
  sort.value = { field: column.field, type }
  page.value = 1
}

function ariaSort(column: Column<Row>) {
  if (!isSortable(column)) {
    return undefined
  }
  if (sort.value?.field !== column.field) {
    return 'none'
  }
  return sort.value.type === 'asc' ? 'ascending' : 'descending'
}

const sortedRows = computed(() => {
  const current = sort.value
  if (props.mode === 'remote' || !current) {
    return props.rows
  }
  const direction = current.type === 'asc' ? 1 : -1
  return [...props.rows].sort((rowA, rowB) => {
    const a = valueOf(rowA, current.field)
    const b = valueOf(rowB, current.field)
    // Empty values go last in both directions.
    if (isEmpty(a) || isEmpty(b)) {
      return Number(isEmpty(a)) - Number(isEmpty(b))
    }
    return compare(a, b) * direction
  })
})

const total = computed(() => (props.mode === 'remote' ? props.totalRows : props.rows.length))
const showsAll = computed(() => !props.paginate || perPage.value < 0)
const pageCount = computed(() => (showsAll.value ? 1 : Math.max(1, Math.ceil(total.value / perPage.value))))
const firstIndex = computed(() => (showsAll.value ? 0 : (page.value - 1) * perPage.value))

const visibleRows = computed(() => {
  if (props.mode === 'remote' || showsAll.value) {
    return sortedRows.value
  }
  return sortedRows.value.slice(firstIndex.value, firstIndex.value + perPage.value)
})

const range = computed(() => {
  if (total.value === 0) {
    return `0 - 0 ${trans('people.people_search_of')} 0`
  }
  const last = showsAll.value ? total.value : Math.min(firstIndex.value + perPage.value, total.value)
  return `${firstIndex.value + 1} - ${last} ${trans('people.people_search_of')} ${total.value}`
})

// Fewer rows than before (a search, a delete) can leave the page past the end.
watch(pageCount, (count) => {
  if (page.value > count) {
    page.value = count
  }
})

function changePerPage(event: Event) {
  perPage.value = Number((event.target as HTMLSelectElement).value)
  page.value = 1
}

function keyOf(row: Row, index: number) {
  return row[props.rowKey] ?? index
}
</script>

<template>
  <div class="data-table">
    <table :class="tableClass">
      <thead>
        <tr>
          <th
            v-for="column in columns"
            :key="column.field"
            :class="column.thClass"
            :style="column.width ? { width: column.width } : undefined"
            :aria-sort="ariaSort(column)"
          >
            <button
              v-if="isSortable(column)"
              type="button"
              :class="['data-table__sort', sort?.field === column.field ? `data-table__sort--${sort.type}` : '']"
              @click="toggleSort(column)"
            >
              {{ column.label }}
            </button>
            <template v-else>
              {{ column.label }}
            </template>
          </th>
        </tr>
      </thead>
      <tbody>
        <tr
          v-for="(row, index) in visibleRows"
          :key="keyOf(row, index)"
          :class="rowClass?.(row)"
          @click="emit('row-click', row, firstIndex + index)"
        >
          <td v-for="column in columns" :key="column.field" :class="column.tdClass">
            <slot
              name="cell"
              :row="row"
              :column="column"
              :value="valueOf(row, column.field)"
              :formatted="formatted(row, column)"
              :index="firstIndex + index"
            >
              {{ formatted(row, column) }}
            </slot>
          </td>
        </tr>
        <tr v-if="visibleRows.length === 0">
          <td :colspan="columns.length" class="data-table__empty">
            <slot name="empty">
              {{ trans('people.people_search_no_results') }}
            </slot>
          </td>
        </tr>
      </tbody>
    </table>

    <div v-if="paginate" class="data-table__footer vgt-wrap__footer">
      <label class="data-table__per-page">
        {{ trans('people.people_search_rows_per_page') }}
        <select :value="perPage" @change="changePerPage">
          <option v-for="option in perPageOptions" :key="option" :value="option">
            {{ option < 0 ? trans('people.people_search_all') : option }}
          </option>
        </select>
      </label>
      <span class="data-table__range">{{ range }}</span>
      <button
        type="button"
        class="data-table__prev"
        :disabled="page <= 1"
        @click="page = page - 1"
      >
        {{ trans('people.people_search_prev') }}
      </button>
      <span class="data-table__page">
        {{ trans('people.people_search_page') }} {{ page }} {{ trans('people.people_search_of') }} {{ pageCount }}
      </span>
      <button
        type="button"
        class="data-table__next"
        :disabled="page >= pageCount"
        @click="page = page + 1"
      >
        {{ trans('people.people_search_next') }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.data-table table {
  width: 100%;
  border-collapse: collapse;
}

.data-table th,
.data-table td {
  padding: 0.75em;
  border-bottom: 1px solid #dcdfe6;
  text-align: start;
}

.data-table th {
  background: linear-gradient(#f4f5f8, #f1f3f6);
  color: #606266;
}

.data-table__sort {
  padding: 0;
  border: 0;
  background: none;
  color: inherit;
  font: inherit;
  cursor: pointer;
}

.data-table__sort--asc::after {
  content: ' ▲';
}

.data-table__sort--desc::after {
  content: ' ▼';
}

.data-table__empty {
  text-align: center;
  color: #909399;
}

.data-table__footer {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: 1em;
  padding: 0.75em;
  font-size: 13px;
  color: #606266;
}

.data-table__footer button {
  border: 0;
  background: none;
  color: #409eff;
  cursor: pointer;
}

.data-table__footer button:disabled {
  color: #c0c4cc;
  cursor: default;
}
</style>
