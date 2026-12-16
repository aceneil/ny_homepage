import type { IconTone, ServerMetricItem, StatusItemData, WeatherData } from '@/types'

// 后端 /api/snapshot 与 SSE 事件的数据结构（与 Rust models.rs 对应）

export interface BackendServiceStatus {
  id: string
  name: string
  category?: string
  icon?: string
  color?: string
  ok: boolean
  status: string
  latency_ms: number
  endpoint?: string
  url?: string
  container?: string
  cpu_percent?: number
  mem_used_bytes?: number
  mem_limit_bytes?: number
  error?: string
  checked_at?: string
}

export interface BackendServerStatus {
  id: string
  name: string
  endpoint?: string
  online: boolean
  status: string
  os?: string
  uptime_days?: number
  cpu_percent?: number
  mem_percent?: number
  disk_percent?: number
  temperature_c?: number
  error?: string
  checked_at?: string
}

export interface BackendDisk {
  name: string
  mount_point: string
  total_bytes: number
  free_bytes: number
}

export interface BackendLocalHost {
  id: string
  name: string
  online: boolean
  os?: string
  hostname?: string
  kernel_version?: string
  uptime_sec: number
  cpu_percent: number
  mem_used_bytes: number
  mem_total_bytes: number
  mem_percent: number
  disk_used_bytes: number
  disk_total_bytes: number
  disk_percent: number
  disks?: BackendDisk[]
  cpu_temperature_c?: number | null
  fan_rpm?: number | null
  swap_used_bytes?: number
  swap_total_bytes?: number
  net_rx_bps: number
  net_tx_bps: number
  load_avg?: [number, number, number]
  checked_at: string
}

export interface BackendWeather {
  city: string
  condition: string
  temperature_c?: number
  feels_like_c: number
  peak_c: number
  bars: number[]
  bar_times?: string[]
  bar_temperatures?: number[]
  highlight_index: number
  current_index?: number
  utc_offset_seconds?: number
  updated_at: string
  source: string
}

export interface BackendSnapshot {
  generated_at: string
  services: BackendServiceStatus[]
  bookmarks: BackendServiceStatus[]
  servers: BackendServerStatus[]
  local_host?: BackendLocalHost | null
  weather?: BackendWeather | null
}

export async function fetchSnapshot(): Promise<BackendSnapshot> {
  const response = await fetch('/api/snapshot', {
    headers: { Accept: 'application/json' },
    cache: 'no-store',
  })
  if (!response.ok) {
    throw new Error(`GET /api/snapshot failed: HTTP ${response.status}`)
  }
  return (await response.json()) as BackendSnapshot
}

const TONE_BY_COLOR: Record<string, IconTone> = {
  '#10b981': 'teal',
  '#22c55e': 'green',
  '#f59e0b': 'amber',
  '#f97316': 'amber',
  '#3b82f6': 'blue',
  '#60a5fa': 'blue',
  '#8b5cf6': 'purple',
  '#a855f7': 'purple',
  '#ef4444': 'rose',
  '#f43f5e': 'rose',
  '#06b6d4': 'cyan',
  '#14b8a6': 'cyan',
  '#6366f1': 'indigo',
  '#64748b': 'slate',
}

const FALLBACK_TONES: IconTone[] = [
  'teal',
  'blue',
  'purple',
  'amber',
  'rose',
  'cyan',
  'green',
  'indigo',
  'slate',
]

function toneFromService(service: BackendServiceStatus): IconTone {
  const byColor = service.color ? TONE_BY_COLOR[service.color.toLowerCase()] : undefined
  if (byColor) return byColor
  let hash = 0
  for (const char of service.id) {
    hash = (hash * 31 + char.charCodeAt(0)) >>> 0
  }
  return FALLBACK_TONES[hash % FALLBACK_TONES.length]
}


/**
 * 卡片上展示端点时，把仅供容器内解析的 host.docker.internal
 * 替换成当前页面访问的宿主机地址（如 192.0.2.10），保留端口。
 */
function displayEndpoint(endpoint: string | undefined | null): string | null {
  if (!endpoint) return null
  const hostname = window.location.hostname
  if (!hostname) return endpoint
  const host = hostname.includes(':') && !hostname.startsWith('[')
    ? `[${hostname}]`
    : hostname
  return endpoint.replace(/^host\.docker\.internal(?=:)/, host)
}

/** 同样把项目地址中的 host.docker.internal 替换为当前访问的宿主机地址。 */
function displayUrl(url: string | undefined | null): string | null {
  if (!url) return null
  const hostname = window.location.hostname
  if (!hostname) return url
  const host = hostname.includes(':') && !hostname.startsWith('[')
    ? `[${hostname}]`
    : hostname
  return url.replace(/^(https?:\/\/)host\.docker\.internal(?=[:/]|$)/i, `$1${host}`)
}

export function mapServiceStatus(service: BackendServiceStatus): StatusItemData {
  return {
    id: service.id,
    name: service.name,
    status: service.status,
    latencyMs: service.latency_ms ?? 0,
    ok: service.ok,
    icon: service.icon,
    tone: toneFromService(service),
    container: service.container ?? null,
    endpoint: displayEndpoint(service.endpoint),
    url: displayUrl(service.url),
    cpuPercent: service.cpu_percent ?? null,
    memUsedBytes: service.mem_used_bytes ?? null,
  }
}

function formatUptimeDays(days: number | undefined): string | undefined {
  if (days == null || !Number.isFinite(days) || days < 0) return undefined
  if (days >= 1) return `${Math.floor(days)}d`
  const hours = days * 24
  if (hours >= 1) return `${Math.floor(hours)}h`
  return `${Math.floor(hours * 60)}m`
}

export function mapServerStatus(server: BackendServerStatus): ServerMetricItem {
  return {
    id: server.id,
    name: server.name,
    endpoint: displayEndpoint(server.endpoint),
    online: server.online,
    os: server.os ?? null,
    uptime: formatUptimeDays(server.uptime_days) ?? null,
    cpu: server.cpu_percent ?? null,
    memory: server.mem_percent ?? null,
    disk: server.disk_percent ?? null,
    temperature: server.temperature_c ?? null,
  }
}

export function mapWeather(weather: BackendWeather | null | undefined): WeatherData | null {
  if (!weather) return null
  return {
    condition: weather.condition,
    temperature: weather.temperature_c ?? null,
    feelsLike: weather.feels_like_c,
    peak: weather.peak_c,
    city: weather.city,
    bars: weather.bars ?? [],
    barTimes: weather.bar_times ?? [],
    barTemperatures: weather.bar_temperatures ?? [],
    highlightIndex: weather.highlight_index ?? 0,
    currentIndex: weather.current_index ?? 0,
    utcOffsetSeconds: weather.utc_offset_seconds ?? 0,
    updatedAt: weather.updated_at,
  }
}
