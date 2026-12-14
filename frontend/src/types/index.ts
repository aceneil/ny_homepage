export type HeaderResourceKind = 'cpu' | 'memory' | 'disk'

export interface HeaderResourceTooltipRow {
  label: string
  value: string
}

export interface HeaderResourceItem {
  kind: HeaderResourceKind
  /** 无障碍名称，如 CPU / 内存 / 磁盘 */
  name: string
  value: string
  label: string
  percent: number
  /** 鼠标悬停时展示的附加信息（CPU：温度/风扇；内存：Swap） */
  tooltip?: HeaderResourceTooltipRow[]
}

/** 仪表盘图标色系 */
export type IconTone =
  | 'teal'
  | 'blue'
  | 'purple'
  | 'amber'
  | 'rose'
  | 'cyan'
  | 'green'
  | 'indigo'
  | 'slate'

/** 服务 / 书签条目 */
export interface StatusItemData {
  id: string
  name: string
  /** 状态文案，如 200 OK / ERROR / 403 Forbidden / PENDING */
  status: string
  latencyMs: number
  ok: boolean
  /** 图标：'home' 使用房屋图标；其余优先匹配 /api/icons/{icon}，失败时显示缩写 */
  icon?: string
  tone: IconTone
  /** 关联的 Docker 容器名（配置后显示容器自身的 CPU / 内存） */
  container?: string | null
  /** 监控端点的 ip:port */
  endpoint?: string | null
  /** 点击卡片打开的项目地址（未配置时回退到 endpoint） */
  url?: string | null
  cpuPercent?: number | null
  memUsedBytes?: number | null
}

/** 服务器监控卡片 */
export interface ServerMetricItem {
  id: string
  name: string
  endpoint?: string | null
  online: boolean
  os?: string | null
  uptime?: string | null
  cpu: number | null
  memory: number | null
  disk: number | null
  temperature: number | null
}

/** 天气面板数据 */
export interface WeatherData {
  condition: string
  temperature: number | null
  feelsLike: number
  peak: number
  city: string
  bars: number[]
  barTimes: string[]
  barTemperatures: number[]
  highlightIndex: number
  currentIndex: number
  utcOffsetSeconds: number
  updatedAt: string
}
