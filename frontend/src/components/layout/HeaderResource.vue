<script setup lang="ts">
import { computed } from 'vue'
import type { HeaderResourceTooltipRow } from '@/types'

const props = defineProps<{
  /** 资源名称，用于无障碍标签，如 CPU / 内存 / 磁盘 */
  name: string
  /** 第一行左侧的数值，如 17% / 12.6 GiB；无数据时为 -- */
  value: string
  /** 第一行右侧的说明，如 CPU / 空闲 */
  label: string
  /** 进度条百分比 */
  percent: number
  /** 悬停时展示的附加信息 */
  tooltip?: HeaderResourceTooltipRow[]
}>()

const clampedPercent = computed(() => {
  if (!Number.isFinite(props.percent)) return 0
  return Math.min(100, Math.max(0, props.percent))
})

const roundedPercent = computed(() => Math.round(clampedPercent.value))

// 进度条按占用率分档：<60% 绿色，60%–90% 黄色，>=90% 红色
const level = computed<'normal' | 'warning' | 'danger'>(() => {
  if (clampedPercent.value >= 90) return 'danger'
  if (clampedPercent.value >= 60) return 'warning'
  return 'normal'
})
</script>

<template>
  <div class="header-stat">
    <a-tooltip position="bottom" :disabled="!tooltip?.length">
      <template #content>
        <div class="header-stat__tooltip">
          <div
            v-for="row in tooltip"
            :key="row.label"
            class="header-stat__tooltip-row"
          >
            <span class="header-stat__tooltip-label">{{ row.label }}</span>
            <span class="header-stat__tooltip-value">{{ row.value }}</span>
          </div>
        </div>
      </template>

      <div class="header-stat__inner">
        <span class="header-stat__icon" aria-hidden="true">
          <slot name="icon" />
        </span>

        <div class="header-stat__body">
          <div class="header-stat__row">
            <span class="header-stat__value">{{ value }}</span>
            <span class="header-stat__label">{{ label }}</span>
          </div>

          <div
            class="header-stat__track"
            role="progressbar"
            :aria-label="`${name}使用率`"
            aria-valuemin="0"
            aria-valuemax="100"
            :aria-valuenow="roundedPercent"
            :aria-valuetext="`${roundedPercent}%`"
          >
            <div
              class="header-stat__fill"
              :class="`header-stat__fill--${level}`"
              :style="{ width: `${clampedPercent}%` }"
            />
          </div>
        </div>
      </div>
    </a-tooltip>
  </div>
</template>

<style scoped>
.header-stat {
  min-width: 0;
}

.header-stat__inner {
  display: flex;
  align-items: center;
  gap: 15px;
  min-width: 0;
  width: 100%;
}

.header-stat__tooltip {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 132px;
  font-family: var(--font-mono);
  font-size: 12px;
  line-height: 1.4;
}

.header-stat__tooltip-row {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 18px;
}

.header-stat__tooltip-label {
  color: #9ca3af;
}

.header-stat__tooltip-value {
  color: #f3f4f6;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.header-stat__icon {
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  color: var(--header-icon);
  transition: color var(--transition-fast);
}

.header-stat__icon :deep(svg) {
  display: block;
  width: 100%;
  height: 100%;
}

.header-stat__body {
  flex: 1 1 auto;
  display: flex;
  flex-direction: column;
  gap: 5px;
  min-width: 0;
}

.header-stat__row {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
  min-width: 0;
  white-space: nowrap;
  line-height: 1.25;
}

.header-stat__value,
.header-stat__label {
  font-size: 16px;
  font-weight: 500;
  letter-spacing: 0.01em;
  font-variant-numeric: tabular-nums;
  transition: color var(--transition-fast);
}

.header-stat__value {
  overflow: hidden;
  text-overflow: ellipsis;
  color: var(--header-value);
}

.header-stat__label {
  flex-shrink: 0;
  color: var(--header-label);
}

.header-stat__track {
  width: 100%;
  height: 6px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--header-progress-track);
  transition: background-color var(--transition-fast);
}

.header-stat__fill {
  height: 100%;
  border-radius: inherit;
  background: var(--header-progress-fill);
  transition: width 0.4s ease, background-color var(--transition-fast);
}

.header-stat__fill--normal {
  background: var(--dash-success);
}

.header-stat__fill--warning {
  background: var(--dash-warning);
}

.header-stat__fill--danger {
  background: var(--dash-danger);
}

/* 中等宽度：收紧间距，保证三项资源与右侧按钮能排在同一行 */
@media (max-width: 720px) {
  .header-stat__inner {
    gap: 8px;
  }

  .header-stat__icon {
    width: 22px;
    height: 22px;
  }

  .header-stat__body {
    gap: 4px;
  }

  .header-stat__value,
  .header-stat__label {
    font-size: 14px;
  }

  .header-stat__track {
    height: 5px;
  }
}

/* 小屏：隐藏图标，让三项资源仍然清晰可读 */
@media (max-width: 500px) {
  .header-stat__inner {
    gap: 0;
  }

  .header-stat__icon {
    display: none;
  }

  .header-stat__value,
  .header-stat__label {
    font-size: 12px;
  }

  .header-stat__row {
    gap: 6px;
  }
}

@media (max-width: 380px) {
  .header-stat__value,
  .header-stat__label {
    font-size: 11px;
  }
}
</style>
