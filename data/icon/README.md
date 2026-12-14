# data/icon 图标目录

把服务图标放在本目录，并让 `docker.json` 中对应条目的 `icon` 字段与文件名（不含扩展名）一致，前端即会自动显示图片图标。

## 命名规则

- JSON：`"icon": "enlia"`
- 图标文件：`icon/enlia.png`（也支持 `svg`、`webp`、`jpg`、`jpeg`、`gif`、`ico`）
- 同名多格式时的优先级：`png` > `webp` > `svg` > `jpg/jpeg` > `gif` > `ico`
- 后端接口：`GET /api/icons/{name}`（例如 `/api/icons/enlia`），由 Nginx 同源代理
- 如果找不到对应文件，前端自动回退为 `icon` 字段文本的字母缩写（例如 `"HA"`）
- 文件名不允许包含路径分隔符或 `..`；单个图标限制 5MB 以内

## Docker 持久化目录

Docker 部署时对应宿主机目录：

```text
~/Documents/docker-data/nyhomepage/icon/
```

放好图标后无需重启：刷新页面即可看到新图标（`icon` 字段未变时路径不变）。
