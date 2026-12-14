import { onMounted, onUnmounted, ref } from 'vue'
import {
  fetchSnapshot,
  mapServerStatus,
  mapServiceStatus,
  mapWeather,
  type BackendLocalHost,
  type BackendServerStatus,
  type BackendServiceStatus,
  type BackendSnapshot,
  type BackendWeather,
} from '@/api/dashboard'
import type { ServerMetricItem, StatusItemData, WeatherData } from '@/types'

const STREAM_EVENTS = [
  'snapshot',
  'config_reloaded',
  'service_updated',
  'bookmark_updated',
  'server_updated',
  'local_host_updated',
  'weather_updated',
] as const

interface StreamPayload {
  type?: string
  data?: unknown
}

/**
 * 仪表盘数据源：首屏拉取 /api/snapshot，之后通过 /api/stream (SSE) 实时更新。
 * 不做任何本地占位数据：后端无数据时界面显示空状态。
 */
export function useDashboard() {
  const services = ref<StatusItemData[]>([])
  const bookmarks = ref<StatusItemData[]>([])
  const servers = ref<ServerMetricItem[]>([])
  const weather = ref<WeatherData | null>(null)
  const localHost = ref<BackendLocalHost | null>(null)
  const loading = ref(true)
  const connected = ref(false)
  const error = ref<string | null>(null)

  let source: EventSource | null = null
  let disposed = false

  function applySnapshot(snapshot: BackendSnapshot) {
    services.value = (snapshot.services ?? []).map(mapServiceStatus)
    bookmarks.value = (snapshot.bookmarks ?? []).map(mapServiceStatus)
    servers.value = (snapshot.servers ?? []).map(mapServerStatus)
    localHost.value = snapshot.local_host ?? null
    weather.value = mapWeather(snapshot.weather)
  }

  function upsertService(item: StatusItemData, isBookmark: boolean) {
    const list = isBookmark ? bookmarks : services
    const index = list.value.findIndex((entry) => entry.id === item.id)
    if (index >= 0) list.value[index] = item
    else list.value.push(item)
  }

  function upsertServer(item: ServerMetricItem) {
    const index = servers.value.findIndex((entry) => entry.id === item.id)
    if (index >= 0) servers.value[index] = item
    else servers.value.push(item)
  }

  function handleEvent(event: Event) {
    const message = event as MessageEvent<string>
    let payload: StreamPayload
    try {
      payload = JSON.parse(message.data) as StreamPayload
    } catch {
      return
    }

    switch (payload.type) {
      case 'snapshot':
      case 'config_reloaded':
        if (payload.data && typeof payload.data === 'object') {
          applySnapshot(payload.data as BackendSnapshot)
        }
        break
      case 'service_updated':
        if (payload.data) upsertService(mapServiceStatus(payload.data as BackendServiceStatus), false)
        break
      case 'bookmark_updated':
        if (payload.data) upsertService(mapServiceStatus(payload.data as BackendServiceStatus), true)
        break
      case 'server_updated':
        if (payload.data) upsertServer(mapServerStatus(payload.data as BackendServerStatus))
        break
      case 'local_host_updated':
        if (payload.data) localHost.value = payload.data as BackendLocalHost
        break
      case 'weather_updated':
        if (payload.data) weather.value = mapWeather(payload.data as BackendWeather)
        break
    }
  }

  async function refresh() {
    try {
      const snapshot = await fetchSnapshot()
      if (disposed) return
      applySnapshot(snapshot)
      error.value = null
    } catch (err) {
      if (disposed) return
      error.value = err instanceof Error ? err.message : String(err)
    } finally {
      if (!disposed) loading.value = false
    }
  }

  function connect() {
    source = new EventSource('/api/stream')
    source.onopen = () => {
      connected.value = true
      error.value = null
      // 重连后重新同步一次，避免网络中断期间遗漏增量事件
      void refresh()
    }
    source.onerror = () => {
      connected.value = false
    }
    for (const eventName of STREAM_EVENTS) {
      source.addEventListener(eventName, handleEvent)
    }
  }

  onMounted(() => {
    void refresh()
    connect()
  })

  onUnmounted(() => {
    disposed = true
    source?.close()
    source = null
  })

  return {
    services,
    bookmarks,
    servers,
    weather,
    localHost,
    loading,
    connected,
    error,
    refresh,
  }
}
