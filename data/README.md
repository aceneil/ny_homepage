# data/ 目录说明

本目录用于保存**所有密钥、端点、位置等私有配置**，除示例模板和说明文件外，默认全部被根目录 `.gitignore` 忽略。Docker 部署时，该目录内容对应宿主机 `~/Documents/docker-data/nyhomepage`，容器内挂载为 `/data`。

当前运行数据已清空：`docker.json` 的 `services` / `bookmarks` 为空数组，`server.json` 的 `servers` 为空数组（仅保留本机 `local_host` 采集），默认没有 `weather.json`（天气面板显示空状态）。

## 文件说明

| 文件 | 是否提交 | 说明 |
| --- | --- | --- |
| `.env.example` | 是 | 私有环境变量模板，列出可能用到的密钥与隐私项 |
| `.env` | 否 | 本地真实值，由 `.env.example` 复制后按需修改 |
| `docker.json` / `server.json` | 否 | 本地运行配置，支持 `${VAR}` 占位符，初始为空数据 |
| `weather.json` | 否 | 天气位置（可选）；不创建时天气采集关闭，面板为空 |
| `*.example.json` | 是 | 配置模板，展示空配置结构与本机采集配置 |
| `keys/` | 仅 `.gitkeep`、`README.md` | SSH 私钥目录，私钥文件不提交 |
| `icon/` | 仅 `README.md` | 服务图标目录；JSON `icon` 字段与文件名（不含扩展名）对应 |

## 添加真实数据

1. 编辑 `data/docker.json` 添加 `services` / `bookmarks`，编辑 `data/server.json` 添加 `servers`。
2. 将涉及的内部 IP、Token、用户名等写入 `data/.env`（并在 `.env.example` 中保留变量名，不要写真实值）。
3. 需要天气时：

```bash
cp data/weather.example.json data/weather.json
# 在 data/.env 中填写 WEATHER_CITY / WEATHER_LAT / WEATHER_LON / WEATHER_TIMEZONE
```

4. 需要 SSH 采集时，将私钥放入 `data/keys/`，权限设为 `600`，并在服务器配置中使用：

```json
"private_key_path": "${SSH_PRIVATE_KEY_PATH}"
```

`.env` 中对应 `SSH_PRIVATE_KEY_PATH=keys/id_ed25519`（相对路径以 `data/` 为基准）。

## 占位符

JSON 配置中的字符串可以写 `${VAR_NAME}`，后端启动时会从 `data/.env`（或系统环境变量，系统环境变量优先）读取并展开，例如：

```json
"token": "${OPENWRT_BESZEL_TOKEN}"
```

- 未定义的变量会导致启动失败并给出明确提示。
- `private_key_path` 使用相对路径时，以 `data/` 目录为基准解析。
- 所有可用变量名及占位示例见 `data/.env.example`。
