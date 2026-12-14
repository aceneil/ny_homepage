<script setup lang="ts">
import { computed, ref } from 'vue'
import DashboardSection from './DashboardSection.vue'

interface CalendarCell {
  key: string
  day: number
  inMonth: boolean
  isToday: boolean
}

const WEEK_DAYS = ['Mo', 'Tu', 'We', 'Th', 'Fr', 'Sa', 'Su']
const today = new Date()
const viewDate = ref(new Date(today.getFullYear(), today.getMonth(), 1))

const monthLabel = computed(() =>
  viewDate.value.toLocaleString('en-US', { month: 'long', year: 'numeric' }),
)

const monthNumber = computed(() => String(viewDate.value.getMonth() + 1).padStart(2, '0'))

const days = computed<CalendarCell[]>(() => {
  const year = viewDate.value.getFullYear()
  const month = viewDate.value.getMonth()
  const firstDay = new Date(year, month, 1)
  // 周一作为一周的起点
  const offset = (firstDay.getDay() + 6) % 7
  const cells: CalendarCell[] = []

  for (let i = 0; i < 42; i++) {
    const date = new Date(year, month, 1 - offset + i)
    cells.push({
      key: `${date.getFullYear()}-${date.getMonth()}-${date.getDate()}`,
      day: date.getDate(),
      inMonth: date.getMonth() === month,
      isToday:
        date.getFullYear() === today.getFullYear()
        && date.getMonth() === today.getMonth()
        && date.getDate() === today.getDate(),
    })
  }
  return cells
})

function changeMonth(delta: number) {
  viewDate.value = new Date(viewDate.value.getFullYear(), viewDate.value.getMonth() + delta, 1)
}
</script>

<template>
  <DashboardSection title="CALENDAR">
    <div class="calendar-card dash-panel">
      <div class="calendar-head">
        <span class="calendar-month">{{ monthLabel }}</span>
        <div class="calendar-nav">
          <button type="button" aria-label="上个月" @click="changeMonth(-1)">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="m15 18-6-6 6-6" />
            </svg>
          </button>
          <span class="calendar-nav__num" aria-hidden="true">{{ monthNumber }}</span>
          <button type="button" aria-label="下个月" @click="changeMonth(1)">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="m9 18 6-6-6-6" />
            </svg>
          </button>
        </div>
      </div>

      <div class="calendar-weekdays" aria-hidden="true">
        <span v-for="day in WEEK_DAYS" :key="day">{{ day }}</span>
      </div>

      <div class="calendar-days" :aria-label="monthLabel">
        <span
          v-for="cell in days"
          :key="cell.key"
          class="calendar-day"
          :class="{ 'is-outside': !cell.inMonth, 'is-today': cell.isToday }"
          :aria-current="cell.isToday ? 'date' : undefined"
        >
          {{ cell.day }}
        </span>
      </div>
    </div>
  </DashboardSection>
</template>

<style scoped>
.calendar-card {
  padding: 20px;
}

.calendar-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 18px;
}

.calendar-month {
  font-family: var(--font-mono);
  font-size: 18px;
  font-weight: 600;
  line-height: 1.2;
  letter-spacing: -0.01em;
  color: var(--dash-text);
  white-space: nowrap;
}

.calendar-nav {
  display: flex;
  align-items: center;
  gap: 4px;
  flex: none;
}

.calendar-nav button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 26px;
  height: 26px;
  padding: 0;
  border: 1px solid transparent;
  border-radius: 8px;
  background: transparent;
  color: var(--dash-muted);
  cursor: pointer;
  transition:
    color var(--transition-fast),
    background-color var(--transition-fast),
    border-color var(--transition-fast);
}

.calendar-nav button:hover {
  color: var(--dash-text);
  background: var(--dash-track);
  border-color: var(--dash-border);
}

.calendar-nav button:focus-visible {
  outline: 2px solid var(--dash-accent);
  outline-offset: 2px;
}

.calendar-nav svg {
  display: block;
  width: 14px;
  height: 14px;
}

.calendar-nav__num {
  min-width: 24px;
  text-align: center;
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--dash-text-soft);
  font-variant-numeric: tabular-nums;
}

.calendar-weekdays,
.calendar-days {
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
}

.calendar-weekdays {
  margin-bottom: 8px;
  font-family: var(--font-mono);
  font-size: 11px;
  color: var(--dash-muted);
}

.calendar-weekdays span,
.calendar-day {
  display: flex;
  align-items: center;
  justify-content: center;
}

.calendar-days {
  row-gap: 4px;
}

.calendar-day {
  height: 34px;
  border-radius: 9px;
  font-family: var(--font-mono);
  font-size: 13.5px;
  color: var(--dash-text-soft);
  font-variant-numeric: tabular-nums;
  transition:
    color var(--transition-fast),
    background-color var(--transition-fast);
}

.calendar-day.is-outside {
  color: var(--dash-muted);
  opacity: 0.55;
}

.calendar-day.is-today {
  color: var(--dash-highlight-text);
  background: var(--dash-highlight);
  font-weight: 700;
}
</style>
