<script setup lang="ts">
import { computed } from 'vue'
import type { StatusItemData } from '@/types'
import AppIconBadge from './AppIconBadge.vue'
import HeartbeatWave from './HeartbeatWave.vue'

const props = withDefaults(defineProps<{
  item: StatusItemData
  /** 本机服务器 CPU / 内存占用（来自后端 local_host 实时探测） */
  hostMetrics?: { cpu: number; mem: number; memUsedBytes: number; memTotalBytes: number } | null
  /** 是否隐藏端点（IP 和端口） */
  hideEndpoint?: boolean
}>(), {
  hostMetrics: null,
  hideEndpoint: false,
})

const usingContainerStats = computed(
  () => props.item.ok && props.item.cpuPercent != null && props.item.memUsedBytes != null,
)

// 仅未关联容器的服务才回退到宿主机 CPU / 内存；关联了容器但没有容器数据时显示 HTTP 状态
const usingHostStats = computed(
  () =>
    props.item.ok
    && !props.item.container
    && !usingContainerStats.value
    && props.hostMetrics != null,
)

const metrics = computed(() => {
  if (usingContainerStats.value) {
    return {
      cpu: props.item.cpuPercent as number,
      memUsedBytes: props.item.memUsedBytes as number,
    }
  }
  if (usingHostStats.value) {
    return {
      cpu: props.hostMetrics!.cpu,
      memUsedBytes: props.hostMetrics!.memUsedBytes,
    }
  }
  return null
})

const statusText = computed(() => {
  if (metrics.value) {
    const cpu = Math.round(metrics.value.cpu)
    const memMb = Math.round(metrics.value.memUsedBytes / (1024 * 1024))
    return `CPU ${cpu}% · MEM ${memMb.toLocaleString('en-US')} MB`
  }
  return `${props.item.status} · ${props.item.latencyMs.toLocaleString('en-US')}ms`
})

const detailTitle = computed(() => {
  const http = `${props.item.status} · ${props.item.latencyMs.toLocaleString('en-US')}ms`
  if (usingContainerStats.value) {
    return `${http} · container ${props.item.container}`
  }
  if (usingHostStats.value) {
    const totalMb = Math.round(props.hostMetrics!.memTotalBytes / (1024 * 1024))
    const usedMb = Math.round(props.hostMetrics!.memUsedBytes / (1024 * 1024))
    return `${http} · host MEM ${usedMb.toLocaleString('en-US')} / ${totalMb.toLocaleString('en-US')} MB`
  }
  return http
})

// 优先使用配置的项目地址，未配置时回退到端点；缺少协议时默认使用 http
const href = computed(() => {
  const target = props.item.url?.trim() || props.item.endpoint?.trim()
  if (!target) return null
  if (/^[a-z][a-z\d+.-]*:\/\//i.test(target)) return target
  return `http://${target}`
})
</script>

<template>
  <component
    :is="href ? 'a' : 'div'"
    class="status-item"
    :class="{ 'status-item--link': href }"
    v-bind="href ? { href, target: '_blank', rel: 'noopener noreferrer' } : {}"
  >
    <AppIconBadge :icon="item.icon" :tone="item.tone" :name="item.name" />

    <div class="status-item__body">
      <div class="status-item__name" :title="item.name">{{ item.name }}</div>
      <div v-if="item.endpoint && !hideEndpoint" class="status-item__endpoint" :title="item.endpoint">
        {{ item.endpoint }}
      </div>
      <div
        class="status-item__status"
        :class="{ 'is-error': !item.ok }"
        :title="detailTitle"
      >
        {{ statusText }}
      </div>
    </div>

    <HeartbeatWave
      :ok="item.ok"
      :label="item.ok ? '容器心跳正常' : '容器心跳异常'"
      :title="item.ok ? '容器心跳：正常' : '容器心跳：异常'"
    />
  </component>
</template>

<style scoped>
.status-item {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
  padding: 10px 0;
  color: inherit;
  text-decoration: none;
}

.status-item--link {
  cursor: pointer;
}

.status-item--link:hover .status-item__name {
  color: var(--dash-accent);
}

.status-item--link:focus-visible {
  outline: 2px solid var(--dash-accent);
  outline-offset: -2px;
  border-radius: 6px;
}

.status-item__body {
  flex: 1 1 auto;
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.status-item__name {
  font-family: var(--font-mono);
  font-size: 14px;
  font-weight: 600;
  line-height: 1.25;
  color: var(--dash-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.status-item__endpoint {
  font-family: var(--font-mono);
  font-size: 11px;
  line-height: 1.3;
  color: var(--dash-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.status-item__status {
  font-family: var(--font-mono);
  font-size: 11.5px;
  line-height: 1.3;
  color: var(--dash-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.status-item__status.is-error {
  color: var(--dash-danger);
}

/* 手机端双列展示时隐藏图标块，把宽度让给名称和状态文字 */
@media (max-width: 500px) {
  .status-item {
    gap: 8px;
    padding: 9px 0;
  }

  .status-item :deep(.icon-badge) {
    display: none;
  }

  .status-item__name {
    font-size: 13px;
  }

  .status-item__status {
    font-size: 11px;
  }
}

@media (max-width: 360px) {
  .status-item__name {
    font-size: 12px;
  }

  .status-item__status {
    font-size: 10px;
  }
}
</style>