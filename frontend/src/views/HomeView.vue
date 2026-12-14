<script setup lang="ts">
import { computed } from 'vue'
import type { HeaderResourceItem } from '@/types'
import { useDashboard } from '@/composables/useDashboard'

// 布局组件
import AppHeader from '@/components/layout/AppHeader.vue'
import AppFooter from '@/components/layout/AppFooter.vue'

// 仪表盘组件
import CalendarPanel from '@/components/dashboard/CalendarPanel.vue'
import WeatherPanel from '@/components/dashboard/WeatherPanel.vue'
import HomelabStatusPanel from '@/components/dashboard/HomelabStatusPanel.vue'
import BookmarksPanel from '@/components/dashboard/BookmarksPanel.vue'
import ServerMetricsPanel from '@/components/dashboard/ServerMetricsPanel.vue'

const { services, bookmarks, servers, weather, localHost } = useDashboard()

function formatMb(bytes: number | null | undefined): string {
  if (bytes == null || !Number.isFinite(bytes) || bytes < 0) return '--'
  const mb = Math.round(bytes / (1024 * 1024))
  return `${mb.toLocaleString('en-US')} MB`
}

function formatBytes(bytes: number | null | undefined): string {
  if (bytes == null || !Number.isFinite(bytes) || bytes < 0) return '--'
  if (bytes === 0) return '0 B'
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB']
  let value = bytes
  let index = 0
  while (value >= 1024 && index < units.length - 1) {
    value /= 1024
    index += 1
  }
  return `${value.toFixed(index === 0 ? 0 : 1)} ${units[index]}`
}

const hostMetrics = computed(() => {
  const host = localHost.value
  if (!host?.online) return null
  return {
    cpu: host.cpu_percent,
    mem: host.mem_percent,
    memUsedBytes: host.mem_used_bytes,
    memTotalBytes: host.mem_total_bytes,
  }
})

const headerResources = computed<HeaderResourceItem[]>(() => {
  const host = localHost.value
  const online = Boolean(host?.online)
  const cpu = online ? host!.cpu_percent : null
  const memory = online ? host!.mem_percent : null
  const disk = online ? host!.disk_percent : null
  const memoryFree = online
    ? Math.max(0, host!.mem_total_bytes - host!.mem_used_bytes)
    : null
  const diskFree = online
    ? Math.max(0, host!.disk_total_bytes - host!.disk_used_bytes)
    : null

  const swapUsed = online ? host!.swap_used_bytes ?? 0 : 0
  const swapTotal = online ? host!.swap_total_bytes ?? 0 : 0
  const hasSwap = swapTotal > 0

  return [
    {
      kind: 'cpu',
      name: 'CPU',
      value: cpu == null ? '--' : `${Math.round(cpu)}%`,
      label: 'CPU',
      percent: cpu ?? 0,
      tooltip: online
        ? [
            {
              label: '温度',
              value:
                host!.cpu_temperature_c == null
                  ? '--'
                  : `${host!.cpu_temperature_c.toFixed(1)} °C`,
            },
            {
              label: '风扇',
              value:
                host!.fan_rpm == null
                  ? '--'
                  : `${host!.fan_rpm.toLocaleString('en-US')} RPM`,
            },
          ]
        : undefined,
    },
    {
      kind: 'memory',
      name: '内存',
      value: online ? formatBytes(memoryFree) : '--',
      label: online ? '空闲' : '内存',
      percent: memory ?? 0,
      tooltip: online
        ? [
            {
              label: 'Swap 占用',
              value: hasSwap
                ? `${formatMb(swapUsed)} / ${formatMb(swapTotal)}`
                : '未启用',
            },
          ]
        : undefined,
    },
    {
      kind: 'disk',
      name: '磁盘',
      value: online ? formatBytes(diskFree) : '--',
      label: online ? '空闲' : '磁盘',
      percent: disk ?? 0,
    },
  ]
})
</script>

<template>
  <div class="modern-deck">
    <AppHeader :resources="headerResources" />

    <main class="dashboard">
      <div class="dashboard-grid">
        <div class="dashboard-col dashboard-col--left">
          <CalendarPanel />
          <WeatherPanel :weather="weather" />
        </div>

        <div class="dashboard-col dashboard-col--center">
          <HomelabStatusPanel :items="services" :host-metrics="hostMetrics" />
          <BookmarksPanel :items="bookmarks" />
        </div>

        <div class="dashboard-col dashboard-col--right">
          <ServerMetricsPanel :servers="servers" />
        </div>
      </div>
    </main>

    <AppFooter />
  </div>
</template>

<style scoped>
.modern-deck {
  display: flex;
  flex-direction: column;
  min-height: 100vh;
}

.dashboard {
  flex: 1 1 auto;
  box-sizing: border-box;
  width: 100%;
  max-width: calc(var(--page-max-width) + var(--page-gutter) * 2);
  margin: 0 auto;
  padding: clamp(20px, 2.2vw, 32px) var(--page-gutter) clamp(32px, 4vw, 56px);
}

.dashboard-grid {
  display: grid;
  grid-template-columns: minmax(260px, 0.9fr) minmax(0, 3fr) minmax(260px, 0.85fr);
  grid-template-areas: 'left center right';
  gap: clamp(16px, 1.8vw, 28px);
  align-items: start;
}

.dashboard-col {
  display: flex;
  flex-direction: column;
  gap: clamp(22px, 2.2vw, 34px);
  min-width: 0;
}

.dashboard-col--left {
  grid-area: left;
}

.dashboard-col--center {
  grid-area: center;
}

.dashboard-col--right {
  grid-area: right;
}

/* 中等宽度：右栏移到下方并横向铺开 */
@media (max-width: 1180px) {
  .dashboard-grid {
    grid-template-columns: minmax(250px, 0.9fr) minmax(0, 1.8fr);
    grid-template-areas:
      'left center'
      'right right';
  }
}

/* 窄屏：单列堆叠，日历与天气并排以节省高度 */
@media (max-width: 840px) {
  .dashboard-grid {
    grid-template-columns: minmax(0, 1fr);
    grid-template-areas:
      'left'
      'center'
      'right';
  }

  .dashboard-col--left {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    align-items: stretch;
    gap: 16px;
  }

  .dashboard-col--left > :deep(.dash-section) {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .dashboard-col--left :deep(.dash-panel) {
    flex: 1 1 auto;
  }
}

@media (max-width: 600px) {
  .dashboard-col--left {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
