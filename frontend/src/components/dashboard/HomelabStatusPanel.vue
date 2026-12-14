<script setup lang="ts">
import { ref } from 'vue'
import type { StatusItemData } from '@/types'
import DashboardSection from './DashboardSection.vue'
import StatusItem from './StatusItem.vue'

defineProps<{
  items: StatusItemData[]
  hostMetrics?: { cpu: number; mem: number; memUsedBytes: number; memTotalBytes: number } | null
}>()

// 默认隐藏 IP 和端口，点击标题旁的眼睛按钮切换显示
const showEndpoints = ref(false)
</script>

<template>
  <DashboardSection title="HOMELAB STATUS">
    <template #extra>
      <button
        type="button"
        class="endpoint-toggle"
        :class="{ 'is-visible': showEndpoints }"
        :aria-label="showEndpoints ? '隐藏 IP 和端口' : '显示 IP 和端口'"
        :aria-pressed="showEndpoints"
        :title="showEndpoints ? '隐藏 IP 和端口' : '显示 IP 和端口'"
        @click="showEndpoints = !showEndpoints"
      >
        <svg
          v-if="showEndpoints"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.8"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M2 12s3.8-6.5 10-6.5S22 12 22 12s-3.8 6.5-10 6.5S2 12 2 12Z" />
          <circle cx="12" cy="12" r="2.8" />
        </svg>
        <svg
          v-else
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.8"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M10.6 5.7A10.9 10.9 0 0 1 12 5.5c6.2 0 10 6.5 10 6.5a17.6 17.6 0 0 1-3 3.7" />
          <path d="M6.4 7.6A17.3 17.3 0 0 0 2 12s3.8 6.5 10 6.5c1.5 0 2.8-.4 4-1" />
          <path d="M9.9 9.9a3 3 0 0 0 4.2 4.2" />
          <path d="m3 3 18 18" />
        </svg>
      </button>
    </template>

    <div v-if="items.length" class="status-grid">
      <StatusItem
        v-for="item in items"
        :key="item.id"
        :item="item"
        :host-metrics="hostMetrics"
        :hide-endpoint="!showEndpoints"
      />
    </div>
    <div v-else class="dash-empty">暂无服务数据</div>
  </DashboardSection>
</template>

<style scoped>
.endpoint-toggle {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  padding: 0;
  border: none;
  border-radius: 6px;
  background: transparent;
  color: var(--dash-muted);
  cursor: pointer;
  transition:
    background-color var(--transition-fast),
    color var(--transition-fast);
}

.endpoint-toggle:hover {
  background: var(--dash-track);
  color: var(--dash-text);
}

.endpoint-toggle.is-visible {
  color: var(--dash-accent);
}

.endpoint-toggle:focus-visible {
  outline: 2px solid var(--dash-accent);
  outline-offset: 1px;
}

.endpoint-toggle svg {
  display: block;
  width: 16px;
  height: 16px;
}
</style>
