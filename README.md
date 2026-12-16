# ny_homepage

自托管的个人主页 / Homelab 仪表盘：前端基于 **Vue 3 + TypeScript + Vite + Arco Design Vue**，后端基于 **Rust + Axum + Tokio**。前端通过 `/api/snapshot` 与 `/api/stream`（SSE）读取实时数据，不使用本地占位数据；没有数据时显示空状态。

> 所有密钥、Token、内部地址、SSH 私钥、天气位置等隐私内容统一放在 `data/`（Docker 部署时为持久化目录 `/data`），由后端读取，真实配置默认被 `.gitignore` 忽略。

---

## 功能

- **页首**：CPU / 内存 / 磁盘资源条（内存与磁盘显示空闲量，进度条按占用比例填充，占用率 60% / 90% 为黄 / 红分档界限，其余为绿）；悬停 CPU 显示温度与风扇转速，悬停内存显示 Memory 内存与 Swap 虚拟内存的占用 / 总量（MB），悬停磁盘显示当前宿主机所有磁盘的占用 / 总容量；日夜主题切换。
- **左栏**：
  - **日历**：当前月份、月份切换、当天高亮。
  - **天气**：基于 Open-Meteo，需配置 `data/weather.json`，否则为空状态。
    - 每天本地 0 点后抓取一次当天数据；当天其余时间由前端计时器（30 秒）推动当前时段高亮，不重复请求接口。
    - 抓取失败每 15 分钟重试一次，成功一次即重置；连续失败 23 小时记录错误并停止抓取，等待重启或配置重载维护。
    - 12 根当天柱子（0 点起每 2 小时一根，取整点温度）+ 第 13 根次日 0 点；时间轴仅显示 `6am`、`2pm`、`10pm`。
    - 当前所在 2 小时时段的柱子高亮，温度显示在该柱子上方；第 13 根永不参与高亮；底部城市居中显示。
- **中栏**：
  - **Homelab 状态**：服务探活、容器 CPU / 内存占用（配置 `monitor.container` 时）、心形心电图式心跳指示（正常为红色爱心 + 动态心电折线与外圈脉冲，异常为橙色爱心 + 带闪动光点的平线与感叹号）；服务卡片展示监控端点 `ip:port`。
  - **Bookmarks**：HTTP / TCP 探活与延迟。
- **右栏**：
  - **服务器监控**：支持 Beszel Agent、Prometheus node_exporter、SSH；卡片展示端点 `ip:port`、系统、运行时间、CPU / 内存 / 磁盘与温度。
- **页脚**：取自 ffneil 的页脚组件，分割线下居中显示 Neil Stem Lab logo、`Powered by Neil Stem Lab` 与当前 build 版本戳，随视口等比缩放并粘附底部。

---

## 技术栈

| 层 | 技术 |
| --- | --- |
| 前端 | Vue 3（`<script setup>`）、TypeScript、Vite、Arco Design Vue |
| 后端 | Rust、Axum 0.8、Tokio、reqwest（rustls）、sysinfo、serde / toml |
| 部署 | Docker 多阶段构建、Docker Compose、Nginx（静态资源 + `/api` 反向代理） |
| 数据 | `data/*.json` + `data/.env` 私有变量 + `data/keys/` 私钥 |

---

## 目录结构

```text
ny_homepage/
├── backend/
│   ├── Cargo.toml / Cargo.lock
│   ├── Dockerfile
│   ├── config/config.toml           # 非敏感运行参数（端口、采集间隔、data 目录等）
│   └── src/
│       ├── main.rs                  # 启动 Axum、初始化 collector supervisor
│       ├── config.rs                # 配置加载、${VAR} 展开与校验
│       ├── models.rs                # 配置、快照、SSE 事件模型
│       ├── state.rs                 # AppState / Snapshot / Broadcast / 热重载
│       ├── api/                     # health、snapshot、SSE、config、icons、power 接口
│       └── collectors/
│           ├── mod.rs               # 采集任务 supervisor
│           ├── probe.rs             # HTTP / TCP 并发探活
│           ├── host.rs              # sysinfo 本机指标
│           ├── beszel.rs            # Beszel / node_exporter / SSH
│           ├── docker.rs            # Docker 容器指标
│           └── weather.rs           # Open-Meteo 每日抓取 + 失败重试
├── data/                            # 私有数据目录（详见 data/README.md）
│   ├── .env.example                 # 环境变量模板（提交）
│   ├── .env                         # 本地真实值（忽略）
│   ├── *.example.json               # 配置模板（提交）
│   ├── docker.json                  # 服务 / 书签配置（忽略）
│   ├── server.json                  # 服务器 / 本机配置（忽略）
│   ├── weather.json                 # 天气位置（忽略，可选）
│   ├── keys/                        # SSH 私钥目录
│   ├── icon/                        # 服务图标目录
│   └── README.md
├── frontend/
│   ├── Dockerfile
│   ├── nginx.conf
│   ├── src/
│   │   ├── api/dashboard.ts         # 后端 snapshot 类型与映射
│   │   ├── components/
│   │   │   ├── dashboard/           # 日历、天气、状态列表、服务器监控等
│   │   │   └── layout/              # AppHeader、HeaderResource、AppFooter
│   │   ├── composables/             # useDashboard、useTheme
│   │   ├── styles/
│   │   ├── types/index.ts
│   │   └── views/HomeView.vue
│   ├── package.json
│   └── vite.config.ts               # 开发环境 /api 代理到 127.0.0.1:1103
├── docker-compose.yml               # Compose 项目名 nyhomepage
├── .gitignore
└── README.md
```

---

## 快速开始（本地开发）

### 环境要求

- Node.js `^20.19.0` 或 `>=22.12.0`
- Rust stable 工具链（推荐 [rustup](https://rustup.rs/)）

### 1. 启动后端

```bash
cd backend
cargo run
# 默认监听 http://127.0.0.1:1103
```

- 指定配置文件：`cargo run -- config/config.toml`
- 或设置 `HOMEPAGE_CONFIG=/path/to/config.toml`
- 运行参数环境变量：`HOMEPAGE_DATA_DIR`、`HOMEPAGE_HOST`、`HOMEPAGE_PORT`

### 2. 启动前端

```bash
cd frontend
npm install
npm run dev
```

本机访问 `http://127.0.0.1:5173`，局域网访问 `http://<宿主机局域网IP>:5173`（Vite 监听 `0.0.0.0`）；`/api` 代理到 `http://127.0.0.1:1103`。

---

## Docker 部署

Compose 项目名为 `nyhomepage`，镜像与容器名为 `nyhomepage-backend`、`nyhomepage-frontend`。

```bash
# 在项目根目录执行
docker compose up -d --build
```

- 容器：`nyhomepage-backend`（内部 1103）、`nyhomepage-frontend`（Nginx，映射宿主机 `1103`）
- 访问地址：`http://127.0.0.1:1103` 或局域网 `http://<宿主机局域网IP>:1103`
- 持久化目录：`~/Documents/docker-data/nyhomepage`，挂载到后端容器 `/data`
  - 存放 `.env`、`docker.json`、`server.json`、`weather.json`（可选）、`keys/`、`icon/` 等配置
  - 后端同时以只读方式将宿主机根目录挂载到 `/host`，用于枚举宿主机全部磁盘分区，供页首磁盘悬停信息展示
  - 前端通过 Nginx 同源代理 `/api`，SSE 已关闭代理缓冲
- 修改 `data/` 目录或通过 `POST /api/config` 更新配置后，后端会热重启采集任务，无需重建镜像

常用命令：

```bash
docker compose ps
docker compose logs -f backend
docker compose down
```

### 局域网访问

项目默认监听所有网卡（`0.0.0.0`）：

| 场景 | 地址 |
| --- | --- |
| Docker 部署 | `http://<宿主机局域网IP>:1103` |
| 前端开发服务器（Vite） | `http://<宿主机局域网IP>:5173` |
| 后端直接运行（`cargo run`） | `http://<宿主机局域网IP>:1103/api/...` |

- 宿主机局域网 IP 可用 `hostname -I` 查看。
- 如无法访问，请检查宿主机防火墙是否放行 `1103` / `5173` 端口。
- 本项目按**可信局域网**设计：API 没有登录鉴权，`POST /api/config` 可修改配置，请勿直接暴露到公网。

---

## 配置与隐私（data/ 或 Docker 的 `/data`）

### 数据文件

| 文件 | 说明 | 是否提交 |
| --- | --- | --- |
| `data/.env` | 密钥与隐私值的真实配置 | 否 |
| `data/.env.example` | 变量清单与示例值 | 是 |
| `data/docker.json` | 服务 / 书签配置 | 否 |
| `data/server.json` | 服务器 / 本机配置 | 否 |
| `data/weather.json` | 天气位置（城市、经纬度、时区，可选） | 否 |
| `data/keys/*` | SSH 私钥 | 否 |
| `data/icon/*` | 服务图标（按 JSON `icon` 字段匹配） | 否（仅 README.md 提交） |
| `data/*.example.json` | 配置模板 | 是 |

`backend/config/config.toml` 只保存端口、采集间隔、并发数、`paths.data_dir` 等非敏感参数；服务、服务器、天气位置等隐私配置在 `data/` 下按需添加，或通过 `POST /api/config` 更新。

### `${VAR}` 占位符

`data/` 下的 JSON 配置支持 `${VAR_NAME}` 占位符，后端加载时展开：

```json
{
  "endpoint": { "ip": "${OPENWRT_IP}", "port": 45876, "scheme": "http" },
  "monitor": {
    "auth": { "type": "bearer", "token": "${OPENWRT_BESZEL_TOKEN}" }
  }
}
```

- 取值优先级：**系统环境变量 > `data/.env`**。
- 缺少变量时后端启动失败并提示变量名。
- 私钥路径使用相对路径时以 `data/` 为基准解析（如 `keys/id_ed25519` → `data/keys/id_ed25519`）。
- `data/weather.json` 中经纬度支持数字或字符串，便于通过 `.env` 注入。
- 添加服务 / 服务器 / 天气时，按 `data/.env.example` 在 `.env` 中补充对应变量。

### 服务图标与卡片显示

- 在 `data/icon/`（Docker 为 `~/Documents/docker-data/nyhomepage/icon/`）放入图标文件，JSON 中 `icon` 字段与文件名（不含扩展名）一致，例如 `"icon": "enlia"`。
- 支持 `png`、`svg`、`webp`、`jpg/jpeg`、`gif`、`ico`，同名优先级 `png > webp > svg > jpg/jpeg > gif > ico`；找不到时前端回退显示字母缩写。
- 服务 / 书签卡片展示监控端点 `ip:port`、探活状态（或容器 CPU / 内存）、心跳指示；书签显示 HTTP 状态码与延迟，服务显示容器或宿主机 CPU / 内存。
- 点击卡片会在新页面打开项目地址：优先使用条目上可选的 `url` 字段（如 `"url": "http://${ENLIA_HOST}:5001"`），未配置时使用端点对应的 `scheme://ip:port`。
- `HOMELAB STATUS` 标题旁的眼睛按钮用于显示 / 隐藏服务卡片的 IP 和端口，默认隐藏。
- 若端点或项目地址配置为 `host.docker.internal`（供容器内访问宿主机），前端会将其自动替换为当前访问页面使用的宿主机地址，保留端口。
- 若要显示某个 **Docker 容器自身**的 CPU / 内存，在 `docker.json` 对应服务的 `monitor` 中增加 `"container": "<容器名>"`；后端通过只读挂载的 `/var/run/docker.sock` 调用 Docker API 采集，未配置 `container` 的服务回退到宿主机指标。

### 变量分组（参考 `data/.env.example`）

| 分组 | 变量 |
| --- | --- |
| 服务与书签端点 | `HOME_ASSISTANT_IP`、`RSSHUB_IP`、`NAVIDROME_IP`、`BOOKMARK_1_IP`、`BOOKMARK_2_IP` |
| 服务器与认证 | `OPENWRT_IP`、`OPENWRT_BESZEL_TOKEN`、`NAS_IP`、`SSH_HOST_IP`、`SSH_USERNAME`、`SSH_PRIVATE_KEY_PATH` |
| 天气位置 | `WEATHER_CITY`、`WEATHER_LAT`、`WEATHER_LON`、`WEATHER_TIMEZONE` |

---

## 后端接口（默认 `127.0.0.1:1103`）

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| GET | `/api/health` | 健康检查与运行时间 |
| GET | `/api/snapshot` | 全量快照（services / bookmarks / servers / local_host / weather，均可为空） |
| GET | `/api/stream` | SSE 推送：首帧全量 snapshot + 增量事件；过慢客户端自动补发全量快照 |
| GET | `/api/icons/{name}` | 读取 `data/icon/` 下与 JSON `icon` 字段同名的图标 |
| GET | `/api/config` | 读取 `data/` 下原始配置模板（保留 `${VAR}`，不返回密钥明文） |
| POST | `/api/config` | 写入原始模板（`{ docker, server, weather }`），校验后原子写回并热重启 collectors |
| POST | `/api/nodes/{id}/power` | 节点电源控制（转发到 `server.json` 中 `monitor.power_control` 配置的接口） |

SSE 事件类型：`snapshot`、`service_updated`、`bookmark_updated`、`server_updated`、`local_host_updated`、`weather_updated`、`config_reloaded`。

### 采集器说明

- `probe`：每个服务 / 书签一个长期任务，`JoinSet` 并发、`Semaphore` 限制同时探活数；支持 HTTP（`expected_status`、`treat_403_as_ok`、headers、method、timeout）与 TCP；配置 `monitor.container` 时同步采集容器 CPU / 内存。
- `host`：基于 `sysinfo` 采集本机 CPU、内存、`/` 分区磁盘、网络速率、负载与运行时间；读取 `/sys/class/hwmon`、`/sys/class/thermal` 获取 CPU 温度与风扇 RPM（不存在则前端显示 `--`），读取 `/proc/meminfo` 获取 Swap 占用。
- `beszel`：
  - `beszel_agent`：JSON 响应 + 点路径 `field_mapping`
  - `prometheus_node_exporter`：抓取文本指标并计算常见 `node_*` 指标
  - `ssh`：调用系统 `ssh` 客户端执行 `monitor.commands`（镜像已安装 `openssh-client`）
- `weather`：Open-Meteo 抓取；每天本地 0 点后抓取一次成功数据并保留最后一次成功数据（不做占位兜底）；抓取失败每 15 分钟重试一次直到成功，连续失败 23 小时记录错误并停止抓取，等待维护；前端计时器驱动当前 2 小时时段高亮，最后第 13 根（次日 0 点）永不作为当前时段高亮。
- 采集失败会保留最近一次成功的服务器指标，仅将状态标为离线并记录错误。

---

## 开发与验证

```bash
# 前端
cd frontend
npm run build

# 后端
cd backend
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

---

## .gitignore 约定

- 忽略 `data/` 下除模板（`.env.example`、`*.example.json`、`README.md`）以及 `keys/`、`icon/` 中的说明文件之外的全部文件。
- 忽略任意位置的 `.env` / `.env.*`（保留 `.env.example`）。
- 忽略 `node_modules/`、`dist/`、`target/`、日志、临时文件、编辑器与系统文件。

提交前可确认私有文件未进入版本库：

```bash
git status --short
git check-ignore -v data/.env data/docker.json data/server.json data/weather.json data/keys/id_ed25519
```
