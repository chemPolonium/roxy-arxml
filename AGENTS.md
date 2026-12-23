# roxy-arxml 协作约定

## 与 canvat 的边界

- 能用 canvat 原生能力实现的 UI/交互/样式，优先直接使用 canvat，不在应用层重复手写。
- 如果认为 canvat 能力不够，不要在本仓库做 workaround，也不要复制、内联或改写一份 canvat 框架代码。
- 遇到 canvat 缺口时，先征得用户同意，再唤醒 canvat session：先按标题搜索标题含 `canvat` 的 session：

  ```powershell
  opencode api session.list --param "search=canvat"
  ```

- 找到已有 canvat session 后，通过 opencode API 的 `tools.opencode.session.prompt` 向其发消息，复用它按 canvat 仓库自身的 `AGENTS.md` 流程完成修改、验证和提交。
- 没有找到时，通过 opencode 接口新建一个指向 canvat 仓库、标题含 `canvat` 的 session，再让其按 canvat 自身的 `AGENTS.md` 流程处理。
- canvat 侧提交完成后，回到本仓库升级 `Cargo.toml` 中 canvat 依赖的 `rev`，并同步更新相关文档（如 `docs/MIGRATION.md`、`docs/PLAN.md`）。
