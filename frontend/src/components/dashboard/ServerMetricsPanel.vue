<script setup lang="ts">
import type { ServerMetricItem } from '@/types'
import DashboardSection from './DashboardSection.vue'

defineProps<{
  servers: ServerMetricItem[]
}>()

function barWidth(value: number | null): string {
  if (value == null || !Number.isFinite(value)) return '0%'
  return `${Math.min(100, Math.max(value, 0))}%`
}

function percentText(value: number | null): string {
  return value == null ? '--' : `${value.toFixed(1)}%`
}

function usedText(value: number | null): string {
  return value == null ? '--' : `${value.toFixed(1)}% used`
}

function temperatureText(value: number | null): string {
  return value == null ? '--' : `${value.toFixed(1)}°C`
}
</script>

<template>
  <DashboardSection title="SERVER METRICS">
    <div v-if="servers.length" class="metrics-list">
      <article
        v-for="server in servers"
        :key="server.id"
        class="metric-card dash-panel"
        :aria-label="`${server.name} 服务器监控`"
      >
        <header class="metric-card__head">
          <div class="metric-card__identity">
            <span
              class="metric-card__dot"
              :class="{ 'is-offline': !server.online }"
              aria-hidden="true"
            />
            <h3 class="metric-card__name" :title="server.name">{{ server.name }}</h3>
            <span class="sr-only">{{ server.online ? '状态正常' : '状态异常' }}</span>
          </div>
          <span class="metric-card__power" aria-hidden="true">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
              <path d="M12 3v9" />
              <path d="M7.2 6.6a8 8 0 1 0 9.6 0" />
            </svg>
          </span>
        </header>

        <div v-if="server.os || server.uptime || server.endpoint" class="metric-card__meta">
          <span v-if="server.endpoint">{{ server.endpoint }}</span>
          <span v-if="server.endpoint && (server.os || server.uptime)" aria-hidden="true">·</span>
          <template v-if="server.os">
            <span>{{ server.os }}</span>
          </template>
          <span v-if="server.os && server.uptime" aria-hidden="true">·</span>
          <span v-if="server.uptime">Uptime {{ server.uptime }}</span>
        </div>

        <div class="metric-list">
          <div class="metric">
            <div class="metric__row">
              <span>CPU</span>
              <span>{{ percentText(server.cpu) }}</span>
            </div>
            <div class="metric__track">
              <div class="metric__fill metric__fill--cpu" :style="{ width: barWidth(server.cpu) }" />
            </div>
          </div>

          <div class="metric">
            <div class="metric__row">
              <span>Memory</span>
              <span>{{ usedText(server.memory) }}</span>
            </div>
            <div class="metric__track">
              <div class="metric__fill metric__fill--memory" :style="{ width: barWidth(server.memory) }" />
            </div>
          </div>

          <div class="metric">
            <div class="metric__row">
              <span>Disk</span>
              <span>{{ usedText(server.disk) }}</span>
            </div>
            <div class="metric__track">
              <div class="metric__fill metric__fill--disk" :style="{ width: barWidth(server.disk) }" />
            </div>
          </div>
        </div>

        <footer class="metric-card__foot">
          <span class="metric-card__temp">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M14 14.8V5a2 2 0 1 0-4 0v9.8a4 4 0 1 0 4 0Z" />
              <path d="M12 9v7" />
            </svg>
            {{ temperatureText(server.temperature) }}
          </span>
        </footer>
      </article>
    </div>
    <div v-else class="dash-empty">暂无服务器监控数据</div>
  </DashboardSection>
</template>

<style scoped>
.metrics-list {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 250px), 1fr));
  gap: 16px;
}

.metric-card {
  display: flex;
  flex-direction: column;
  gap: 12px;
  min-width: 0;
  padding: 18px;
}

.metric-card__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.metric-card__identity {
  display: flex;
  align-items: center;
  gap: 9px;
  min-width: 0;
}

.metric-card__dot {
  flex: none;
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--dash-success);
  box-shadow: 0 0 0 3px rgba(32, 190, 98, 0.14);
}

.metric-card__dot.is-offline {
  background: var(--dash-danger);
  box-shadow: 0 0 0 3px rgba(230, 83, 77, 0.14);
}

.metric-card__name {
  margin: 0;
  font-family: var(--font-mono);
  font-size: 17px;
  font-weight: 600;
  line-height: 1.2;
  color: var(--dash-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.metric-card__power {
  flex: none;
  display: inline-flex;
  width: 17px;
  height: 17px;
  color: var(--dash-muted);
}

.metric-card__power svg {
  display: block;
  width: 100%;
  height: 100%;
}

.metric-card__meta {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: -5px;
  font-family: var(--font-mono);
  font-size: 11.5px;
  color: var(--dash-muted);
}

.metric-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
  margin-top: 2px;
}

.metric__row {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 10px;
  margin-bottom: 5px;
  font-family: var(--font-mono);
  font-size: 11.5px;
  color: var(--dash-text-soft);
}

.metric__row span:last-child {
  color: var(--dash-text);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.metric__track {
  height: 6px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--dash-track);
}

.metric__fill {
  height: 100%;
  border-radius: inherit;
  transition: width 0.45s ease, background-color var(--transition-fast);
}

.metric__fill--cpu {
  background: var(--dash-bar-1);
}

.metric__fill--memory {
  background: var(--dash-bar-2);
}

.metric__fill--disk {
  background: var(--dash-bar-3);
}

.metric-card__foot {
  display: flex;
  align-items: center;
  padding-top: 2px;
}

.metric-card__temp {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--dash-muted);
  font-variant-numeric: tabular-nums;
}

.metric-card__temp svg {
  display: block;
  width: 14px;
  height: 14px;
}
</style>
