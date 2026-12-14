<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { WeatherData } from '@/types'
import DashboardSection from './DashboardSection.vue'

const WEATHER_TICK_MS = 30_000

const props = defineProps<{
  weather: WeatherData | null
}>()

// 天气数据每天只抓取一次，当前时段的高亮由前端计时器推动更新
const nowMs = ref(Date.now())
let tickTimer: ReturnType<typeof setInterval> | undefined

onMounted(() => {
  tickTimer = setInterval(() => {
    nowMs.value = Date.now()
  }, WEATHER_TICK_MS)
})

onUnmounted(() => {
  if (tickTimer !== undefined) {
    clearInterval(tickTimer)
    tickTimer = undefined
  }
})

const activeIndex = computed(() => {
  const weather = props.weather
  if (!weather?.bars.length) return 0
  const localHour = new Date(
    nowMs.value + weather.utcOffsetSeconds * 1000,
  ).getUTCHours()
  // 最后一根是明天 0 点，永不作为当前时段高亮
  const lastActiveIndex = Math.max(weather.bars.length - 2, 0)
  return Math.min(Math.floor(localHour / 2), lastActiveIndex)
})

const timeTicks = computed<{ index: number; label: string }[]>(() => {
  const weather = props.weather
  if (!weather || !weather.bars.length) return []

  const labels: { index: number; label: string }[] = [
    { index: 3, label: '6am' },
    { index: 7, label: '2pm' },
    { index: 11, label: '10pm' },
  ]
  return labels.filter((tick) => tick.index < weather.bars.length)
})

const activeTemperature = computed(() => {
  const weather = props.weather
  if (!weather) return null
  const value = weather.barTemperatures[activeIndex.value]
  return typeof value === 'number' && Number.isFinite(value) ? value : weather.peak
})

function barTitle(index: number): string {
  const weather = props.weather
  if (!weather) return ''
  const time = weather.barTimes[index] ?? ''
  const temp = weather.barTemperatures[index]
  const temperature = typeof temp === 'number' && Number.isFinite(temp)
    ? `${temp.toFixed(1)}°C`
    : ''
  return [time, temperature].filter(Boolean).join(' · ')
}
</script>

<template>
  <DashboardSection title="WEATHER">
    <div v-if="weather" class="weather-card dash-panel">
      <div class="weather-now">
        <div class="weather-summary">
          <div class="weather-condition">{{ weather.condition }}</div>
          <div class="weather-feels">Feels like {{ weather.feelsLike }}°C</div>
        </div>
      </div>

      <div
        v-if="weather.bars.length"
        class="weather-chart"
        role="img"
        :aria-label="`今日每 2 小时气温趋势，最高 ${weather.peak}°C`"
      >
        <div class="weather-bars" aria-hidden="true">
          <div v-for="(height, index) in weather.bars" :key="index" class="weather-bar-wrap">
            <span v-if="index === activeIndex" class="weather-value">
              {{ activeTemperature }}°
            </span>
            <span
              class="weather-bar"
              :class="{ 'is-current': index === activeIndex }"
              :style="{ height: `${height}px` }"
              :title="barTitle(index)"
            />
          </div>
        </div>

        <div
          class="weather-times"
          aria-hidden="true"
          :style="{ gridTemplateColumns: `repeat(${weather.bars.length}, minmax(0, 1fr))` }"
        >
          <span
            v-for="tick in timeTicks"
            :key="tick.index"
            :style="{ gridColumn: tick.index + 1 }"
          >
            {{ tick.label }}
          </span>
        </div>
      </div>

      <div class="weather-city">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M20 10c0 5.2-8 11-8 11s-8-5.8-8-11a8 8 0 1 1 16 0Z" />
          <circle cx="12" cy="10" r="2.8" />
        </svg>
        <span>{{ weather.city }}</span>
      </div>
    </div>
    <div v-else class="dash-empty">暂无天气数据</div>
  </DashboardSection>
</template>

<style scoped>
.weather-card {
  position: relative;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  padding: 20px;
  text-align: left;
}

.weather-card::before {
  content: '';
  position: absolute;
  top: -72px;
  right: -46px;
  width: 200px;
  height: 200px;
  border-radius: 50%;
  background: radial-gradient(circle, var(--dash-weather-glow), transparent 68%);
  pointer-events: none;
}

.weather-now {
  position: relative;
  display: flex;
  align-items: center;
  min-width: 0;
}

.weather-summary {
  min-width: 0;
}

.weather-condition {
  font-family: var(--font-mono);
  font-size: 15px;
  font-weight: 600;
  line-height: 1.3;
  letter-spacing: -0.01em;
  color: var(--dash-text);
}

.weather-feels {
  margin-top: 4px;
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--dash-muted);
}

.weather-chart {
  position: relative;
  margin-top: 16px;
}

.weather-bars {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  height: 64px;
}

.weather-bar-wrap {
  position: relative;
  flex: 1 1 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: flex-end;
  gap: 2px;
  height: 100%;
}

.weather-bar {
  display: block;
  width: 100%;
  max-width: 8px;
  min-width: 4px;
  border-radius: 999px;
  background: var(--dash-bar-muted);
  transition: height 0.35s ease, background-color var(--transition-fast);
}

.weather-bar.is-current {
  background: var(--dash-bar-2);
  box-shadow: 0 0 12px rgba(96, 165, 250, 0.35);
}

.weather-value {
  font-family: var(--font-mono);
  font-size: 11px;
  font-weight: 500;
  line-height: 1;
  color: var(--dash-text);
  white-space: nowrap;
}

.weather-times {
  display: grid;
  margin-top: 8px;
  font-family: var(--font-mono);
  font-size: 11px;
  color: var(--dash-muted);
}

.weather-times span {
  text-align: center;
  white-space: nowrap;
}

.weather-city {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  margin-top: 14px;
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--dash-text-soft);
}

.weather-city svg {
  display: block;
  flex: none;
  width: 14px;
  height: 14px;
  color: var(--dash-muted);
}
</style>
