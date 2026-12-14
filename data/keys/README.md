# SSH 私钥目录

- 将 SSH 私钥放在本目录（例如 `id_ed25519`），目录内除本说明和 `.gitkeep` 外的文件都会被 `.gitignore` 忽略。
- `data/server.json` 中的 `private_key_path` 支持 `${SSH_PRIVATE_KEY_PATH}` 占位符，相对路径以 `data/` 为基准。
- 私钥文件权限建议设置为 `600`。
