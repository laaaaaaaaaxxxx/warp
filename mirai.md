

## 自构建

oss:自构建
- What:
  - 自建的 Warp fork [laaaaaaaaaxxxx/warp](https://github.com/laaaaaaaaaxxxx/warp)，AGPL 全 Rust 可构建，产物 `WarpOss.app`（`Channel::Oss` / arm64 / ad-hoc 签名）。

oss:分支
- What:
  - `master` 是唯一的长期分支，承载全部自有补丁（默认）。
- Why:
  - `warpctrl-cursor-inspect` 被甩下 28 commit 从未并入，`warpctrl-code-review-cursor` 07-08 侧枝投用未并回（07-12 收编并 rebase 至 `f9a0bf80`，同日删两侧枝 ＋ 清 1067 根上游快照分支）；两次都是功能失传。
- Rules:
  - 同步基线为 `upstream/master`。
  - agent: 正式产物只从 `master` 出；worktree 分支的构建只供验收。
  - agent: 装过 worktree 构建的分支，验收通过即合进 `master`。
  - agent: 同步后可执行程序必须编过：`cargo check -p warp --bins --features gui`
  - agent: 同步后 `warp_tui` 的测试必须全过：`cargo nextest run -p warp -p warp_tui --lib -E 'package(warp_tui)'`

oss:机器分工
- What:
  - 三台各司一职：[[MiniPC]] 编译与实跑，[[parallels]] 虚拟机取证，[[mac]] 交付。
- How:
  - 写代码 / rebase 上游 / 解冲突 / 编译 / GUI 实跑 → [[MiniPC]] 的 `/root/project/warp`（`master`），画面经 Xvfb `:99` ＋ VNC 看，坐标见该实体「一、身份」
  - 改动落在 macOS 专属物上，或在 [[MiniPC]] 上跑完仍下不了结论 → 开 [[parallels]] 虚拟机 `agent@10.211.55.7`（公钥免密）取证，规格与限制见该实体「基础设施」
  - 出正式产物 → 云端 `build-warp-oss.yml`
  - 换装 → [[mac]]，`Warp.app` 实际被人用的就是这台
- Rules:
  - macOS 专属物按判据认、不按清单认；已知的几类是举例：换装授权框（TCC / 钥匙串 / cdhash）、Metal 渲染下的实际外观、`WarpOss.app` 这个交付物本体的实跑、自绘应用的 AX / `cliclick` 坐标交互。
  - 两个 fork 同时冷编会互抢 16 线程，错开跑。
  - `target` 落 `/root/project/warp/target`，与 codex 仓库的 `mirai.md` 共用 `~/.cargo/registry`，冷编时直接命中对方缓存；磁盘实占见 [[MiniPC]]「一、身份」。
- must never:
  - 拿 [[MiniPC]] 做验收——Linux 上没有 macOS 专属物的对应物，验不了。

oss:dev 编译
- How:
  - 在 [[MiniPC]] 上编 → `./script/run`（Linux 分支内部走 `cargo run --bin warp-oss --features gui`；`--dont-open` 是 macOS 专属、Linux 侧被忽略）
  - 在虚拟机上编 → `./script/run --dont-open`
  - 首次装环境 → [[MiniPC]] 走上游 `script/linux/install_runtime_deps` 一趟装齐；虚拟机侧 2026-07-31 一次性装入，清单见 [[parallels]]
- Rules:
  - 一律走 `./script/run`。
  - 跑 `warp` 的测试带 `--lib`，`integration` 另起一步串行编。
  - `./script/run` 起的实例，实跑结束就停。
- must never:
  - 混用裸 `cargo build -p warp`——feature 集与 `./script/run` 不同、互踩缓存，实测 278s vs 62s。

oss:release
- How:
  - 在 `macos-26` 上 `workflow_dispatch` 手动触发 `build-warp-oss.yml` → 出 `WarpOss.app`
  - 触发回 422「Actions has been disabled for this repository」→ GitHub 因用量停了 fork 的工作流，接口仍报已启用；到仓库 Actions 页点重新启用，未手动停用的工作流随之恢复
  - 排队约 15 分钟、零步骤失败，注记「not acquired by Runner」→ macOS 缺机器，构建一发起 runner-retry 仓库的 `mirai.md` 就守着原样重跑，不用手动；守满 6 小时仍没分到才要人再发

oss:上游落差
- What:
  - 建远端会话那条链时撞见的上游行为，判定不修；这里只留复现判据，下次撞上直接照查。
- Why:
  - 订阅那一跳的另一端是官方预编译的 remote-server 二进制，只改客户端等于拿补丁去掩一个看不见的时序。
- 取舍:
  - 远端文件树与搜索偶发为空：2026-08-17 观察：索引、仓库检测、导航三样都正常，唯独订阅未建立；同一现象出现在 `lab`、`lab.EPY-558`、`lab.test` 上，与自建补丁无关。
  - 命令纠错把本机块配远端会话：不影响功能，代价是每次命令完成后一次白付的跨机往返与日志噪声。
- How:
  - 远端文件树与搜索偶发为空：远端 worktree 打开后，文件树列不出内容、搜索也搜不到；间歇发生，复测与重开 worktree 可自愈。
    -- 远端 `/root/.local/state/warp-terminal/oz/warp.log`：有 `Created index` / `Finished syncing` → 远端已备好；缺 `FileModel subscribed to repository` → 断在客户端订阅；`Failed to remove repo watcher: WatchNotFound` 计数偏高。
    -- 本机 `~/Library/Logs/warp-oss.log`：`FileTreeAction::ItemClicked` 的 `root` 指向哪个路径 → 判树认的根对不对。
  - 命令纠错把本机块配远端会话：块完成时取的是当前活动会话、而非该块自己的会话（`view.rs` 的 `maybe_generate_command_suggestions`），于是本机块的 pwd 被塞进远端命令：`cd /Users/… && git branch` 在远端必败。
    -- 远端日志里 `grep -c 'cd /Users/'`——2026-08-17 单份日志 2014 条，全部 `exit_code=1`。

oss:commit
- Rules:
  - 一个 commit 一条。
  - 活跃项按 `master` 的 rebase 顺序排列，退役项置后、不参与该顺序。
  - 不记 SHA——同步重写历史，当前哈希查 `git log upstream/master..master`。

---

## 补丁

commit:云端构建
- title:
  - ci: free macOS cloud build (WarpOss.app, arm64)

commit:warpctrl 启用 ＋ 工作目录 / 文件路径
- title:
  - warpctrl: enable in OSS build + expose working_directory/file_path in pane inspect
- How:
  - 新装 → Settings → Scripting → warpctrl CLI 选 `Enabled`
  - 没开 → `warpctrl` 子命令仍可用但一律回 `no_instance`，`$XDG_RUNTIME_DIR/warp/local-control/` 为空、app 日志零条目，不报错不提示

commit:Code Review 光标
- title:
  - ✨ feat(warpctrl): expose Code Review cursor line/column in pane inspect

commit:编辑器 pane 光标
- title:
  - ✨ feat(warpctrl): expose editor pane cursor_line/column in pane inspect

commit:code_review_open 换源
- title:
  - ✨ feat(warpctrl): read per-tab right_panel_open as code_review_open

commit:sync-upstream
- title:
  - 🔧 chore(ci): 新增 sync-upstream，云端重建补丁到上游最新

commit:sync-upstream 换 PAT
- title:
  - 🔧 chore(ci): sync-upstream 改用 SYNC_PAT 推送

commit:tab 颜色状态
- title:
  - ✨ feat(local_control): pane inspect 增补 tab 颜色配置状态

commit:rich_input_open
- title:
  - ✨ feat(warpctrl): pane inspect 增补 rich_input_open

commit:cli_agent
- title:
  - ✨ feat(warpctrl): pane inspect 增补 cli_agent

commit:pane 分组标题回到 opt-in
- title:
  - 🔥 fix(vertical_tabs): 分组标题回到 opt-in，未命名的多 pane 组不渲染

commit:input 多行直灌
- title:
  - ✨ feat(warpctrl): input insert/replace 放行换行与 tab
- Rules:
  - 外部调用方必须等目标 pane 回到可写 prompt 再发；`ok` 与 `input submit` 一样不承载送达。
  - 后续文本若由同一 zsh 命令产生，优先 `print -z` 压入 ZLE buffer stack，让 shell integration 在新提示符接回 shell-reported typeahead，不从外部猜等待时长——VM 执行期 / 空闲期四组见 EPY-494，真实 [[MiniPC]] 的成功、失败与 Unicode / 引号分支见 [[shortcuts.py]] `warp_wt_merge`（EPY-551）。

commit:文件树重新可见时补做定位
- title:
  - 🐛 fix(file_tree): 面板重新可见时补做活动文件定位
- How:
  - `left_panel_open` 翻转 → 经 `set_is_active` → 补做定位
  - 左面板内切换 `is_file_tree_active` → 同一入口 → 补做定位

commit:CLI agent 后台打开 Rich Input
- title:
  - ✨ feat(warpctrl): 支持后台打开 CLI agent Rich Input

commit:CLI agent 后台提交 Rich Input
- title:
  - ✨ feat(warpctrl): 支持后台向 CLI agent 提交输入

commit:SSH 远程会话的代码能力
- title:
  - ✨ feat(oss): 强开 SshRemoteServer，补上 SSH 远程会话的代码能力

commit:pane 绝对宽度
- title:
  - ✨ feat(warpctrl): pane.resize 加 --width，给单个 pane 定绝对宽度
- Why:
  - 语义上左侧第一个 pane 恒为 Agent 终端，只要它有确定宽度、右侧自然吃余量，别的全归脚本编排；而上游只有「按固定步长推分隔条」与「双击等分」，都给不出一个确定的宽度（EPY-512）。
  - 按轴给绝对值把它整条吃掉——纵轴同样给得出确定值，账上留一条就够（EPY-674）。
- 取舍:
  - 唯一消费者 [[shortcuts.py]] `warp_pane_width` 同批废弃，它那套 `点 = (列 + 4) × 8` 换算随之作废。
- How:
  - 不 revert——`--width` 与四层走查器就地改成按轴，代码活在 `commit:pane 增强` 那条里
- Rules:
  - 列 ↔ 点换算（默认字号）：macOS `列 = 点 / 8 − 4`，Linux（[[MiniPC]]）`列 ≈ 点 / 7.94 − 4.8`；两边 832 点同样落 100 列。改字号即全错且不报错，重标法是取三个宽度各读一次列数。
  - 落点只由 `width` 决定，与调用时歪成什么样无关，重复调用不移动。
  - 不抢焦点——目标经 `target_pane_id` 解析，不走 `focus_explicit_pane_target`。
  - 夹取沿用上游 `get_minimum_pane_size`，不自造尺寸策略。
- must never:
  - 拿比例当宽度——`--balance <k>` 试过、合入过又退役，比例给不出固定宽度，窗口一变实际列数就跟着变。

commit:SSH 会话中的 OSC 8 远端出处跳转
- title:
  - 🐛 fix(terminal): 修复 SSH 会话中的 OSC 8 远端跳转

commit:Code Review SSH 文件返回
- title:
  - 🐛 fix(warpctrl): 保留 Code Review SSH host
- Why:
  - 旧链把 Code Review 的远程 location 压成纯路径字符串，`file.open` 再按本地 `PathBuf` 打开，故从 SSH Code Review 返回时得到同路径的空本地文件（EPY-531）。
- How:
  - `file open` 带 `--remote-host-id` → 构造 `RemotePath`、沿 `CodeSource::FileTree` 打开
  - 省略该参数 → 保持既有本地路径语义

commit:pane 远端身份
- title:
  - ✨ feat(warpctrl): pane 出远端 host id 与 label
- How:
  - 编辑器 pane → 从活动 tab 的 `LocalOrRemotePath` 取 host
  - 终端 pane → 从 `pwd_as_local_or_remote()` 取 host
  - 取得 host ID → 由 `RemoteServerManager` 解析并同时返回 label

commit:项目浏览器按名隐藏
- title:
  - ✨ feat(file_tree): 项目浏览器支持按名隐藏非 dotfile 条目
- 取舍:
  - 按裸名匹配、机器级一份，无项目级覆盖。
  - 上游无按规则隐藏的设计（EPY-312 已核），不设退役判据；自建在 `file_tree/view.rs` ＋ `settings/code.rs` 共 31 行纯追加，按冲突面持有。

commit:分屏继承 ＋ 重启重连
- title:
  - ✨ feat(EPY-559): 分屏继承远端会话，重启自动连回
- 取舍:
  - 只记单参数 `ssh`；多参数无法安全嵌进 hook JSON，不记即退回旧行为。
  - agent pane 与会话 fork 不继承。
  - 重启只能重连、命令块可见——ControlMaster 与远端 shell 都不跨进程存活。
  - 承重前提在服务端：一条连接最多 `MaxSessions` 条复用会话（sshd 默认 10），每个继承 pane 占一条直到关闭。[[MiniPC]] 已设 `MaxSessions 100`（2026-08-17，备份 `sshd_config.bak.EPY-559`）；已建立的连接仍按旧上限，reload 只对新连接生效。

commit:补齐新增字段的测试字面量
- title:
  - ✅ test(EPY-559): 补齐新增字段的测试字面量

commit:tab create 落到指定目录 / 远端主机
- title:
  - ✨ feat(warpctrl): tab create 支持落到指定目录与远端主机
- 取舍:
  - 远端分支有活连接就复用、没有就由该 pane 自拨一条（`0c901218`，2026-08-18）；不静默退化成一个指着远端路径的本机 shell。
  - 给已有动作加参数、不新增动作——省掉 catalog / bridge / resolver / CLI / 计数断言那一整套固定接线（先例见 pane 绝对宽度）。

commit:复用会话用尽时改为自拨连接
- title:
  - 🐛 fix(EPY-559): 复用会话用尽时改为自拨连接，并停止吞掉失败原因

commit:没有可复用连接时自拨
- title:
  - ✨ feat(EPY-559): 没有可复用连接时自拨，指向未开主机不再算错误

commit:读回输入缓冲区
- title:
  - ✨ feat(warpctrl): input 域补上读回缓冲区的能力
- 取舍:
  - 取值走 `.update()` 而非 `.read()`：闭包签名未验，照同函数上两行的 `input.replace` 写，代价是纯读动作走可变上下文。

commit:input.get 补出光标位与选区态
- title:
  - ✨ feat(warpctrl): input.get 补出光标位与选区态

commit:选中功能增强
- title:
  - ✨ feat(EPY-648): 选中功能增强——读、写、载体、起止、多选与取消
- 取舍:
  - `set` 的越界坐标由编辑器钳到最近合法位置、不报错；读回来报的是实际落点。
  - 终端不可 `set`——没有文件行号，调用方无坐标系可指。
  - 输入区可 `set`、`clear` 却不碰它——`set` 是调用方点名要设那一格，`clear` 收的是用完的上下文选中，而输入框里的从来不是上下文。
  - 编辑器 pane 只读、只设活动 tab；同 pane 其它 tab 的选中够不到。
  - 读挂 `pane inspect` / `pane list` 两处、不另开读动作，一并继承「`pane inspect` 在 Warp 非前台时全字段 null」这条边界。

commit:input.submit 接终端
- title:
  - ✨ feat(warpctrl): input.submit 接上终端载体

commit:CLI agent 后台关闭 Rich Input
- title:
  - ✨ feat(EPY-657): 新增 Rich Input 定向关闭

commit:补齐三条补丁遗漏的测试字面量与匹配分支
- title:
  - ✅ test(warpctrl): 补齐三条补丁遗漏的测试字面量与匹配分支

commit:pane 增强
- title:
  - ✨ feat(EPY-674): pane 尺寸按轴读写，拆分不再切走可见 tab
- 取舍:
  - 背景 tab 的 pane 报尺寸为 0——读的是渲染过的元素，没渲染过就没有。
  - 拆当前 tab 时新 pane 仍拿走焦点，那是上游 `Add` 的既有行为，未改。
- Rules:
  - 绝对尺寸走 `--axis <horizontal|vertical>` ＋ `--size <点>`；`--width` 不保留。
  - 拆分仍聚焦目标 pane——`Add` 不接收 pane id、只拆所在 group 的聚焦 pane，删掉这一跳 `--pane` 就静默失效。
  - 「人在哪」读 `is_visible_focus`：pane 在自己 tab 里聚焦 ＋ 该 tab 是窗口当前显示的，两个判据都不读活动窗口。

commit:pane tabs 增强
- title:
  - ✨ feat(EPY-674): 控制面接上 tab 分组的建、改名、关组与关组上方
- 取舍:
  - 「把已有 tab 并进已有组」做不到——建组只能从单个 tab 起，`MoveTabToGroup` 未接。
  - 继承 `metadata_config` 族既有限制：只认 active 或不透明 window id，不认 `--window-index`。
- Rules:
  - 组靠「组内任一 tab」点名，不新开 `--group` 选择器——组 id 是每次重启重铸的 Uuid，是读回的身份不是可键入的坐标。
  - 改组名直写模型并先发 `CancelActiveRename`；不派发上游 `RenameTabGroup`，那只开编辑器。

commit:右面板宽度读写
- title:
  - ✨ feat(EPY-678): 控制面补上右面板宽度的读与写
- 取舍:
  - 面板同时装 Code Review 与 agent management，两者共用这一份宽度。
  - 跨重启存活未实测：随 `WindowSnapshot` 走，只当读到、不当验过。
- Rules:
  - 写的是上游拖拽条写的同一份 `ResizableState`，夹取沿用上游 `clamp_size`，不引入尺寸策略。
  - `pane.resize` 一行未动——一条命令只写一份状态，两块态那一跳另开动作。

commit:语言服务启用
- title:
  - ✨ feat(EPY-692): 控制面接上语言服务启用
- 取舍:
  - 只启用已装的服务，不下载不安装。
  - 起失败后同会话内不可重试——上游 `has_started()` 把 `Failed` 也算起过，第二发被跳过且不打日志。
- Rules:
  - 派发设置页开关派发的同一条动作，不另写启用序列。

commit:编辑器光标位置链
- title:
  - ✨ feat(EPY-693): 编辑器光标位置链，控制面接出回退与前进
- 取舍:
  - 无条件居中，不是 VS Code 的「不在视野才居中」——Warp 的 `AutoScrollMode` 没有那一档。
  - 同文件 10 行以内的跳定义不单独成点——上游用 `reason` 区分导航来源，`SelectionChanged` 不带这个信息。
- Rules:
  - 成点判据与链长取上游共识：换文件、或同文件相隔 ≥10 行；上限 50 条。
  - 落点认聚焦的编辑器 pane，不认顺序。
  - 键位不在 Warp 内注册——本补丁只出控制面动作。

commit:提示词压过命令与技能
- title:
  - ✨ feat(EPY-711): 提示词分数压过命令与技能
- Rules:
  - 倍数乘在丢弃门 `score <= 25` 之后，那道门的语义不动

commit:tabs 后台布置
- title:
  - ✨ feat(EPY-720): 控制面加 pane 搬家与后台创建，登记四个组动作
- 取舍:
  - `--background` 只支持终端 tab，agent / default 两类回 `unsupported_action`。
  - 搬走一个 tab 的最后一个 pane，该 tab 随之关闭——拖放本就是这个语义，未改。
- 否定方案:
  - 跨窗口搬 pane——上游只有 tab 粒度的拖拽状态机（`cross_window_tab_drag.rs` 2019 行，对外只有状态查询、无直调入口），与本条不在一个量级，[[seed]] 定不做。
  - `window.create` 也吃 `--background`——窗口没有「开在别的窗口背后」这个形态，该参数显式拒绝。
- How:
  - 要把 pane 挪到别处时
    -- 进已有 tab → `pane move --dest-tab <TAB> [--direction]`
    -- 自成一个 tab → `pane move --dest-new-tab`
  - 要在人不被打断的前提下创建时
    -- `pane split` / `tab create` / `tab group create` / `tab group new-tab` 各加 `--background`
  - 要摆布组时
    -- 解散 → `tab group ungroup`
    -- 单个 tab 进出 → `tab group move-tab` / `remove-tab`
    -- 整组换位 → `tab group move --direction up|down`
- Rules:
  - 新 tab 的 id 从插入点取，不从活动位反查。
  - 组里的 tab 换邻居只能整组移或先脱组，`tab.move` 对它恒无效。
  - 落点方向省略时取 `right`；目的地就是 pane 当前所在的 tab 时拒绝。

commit:bootstrap 中的终端不抢焦点
- title:
  - 🐛 fix(EPY-720): bootstrap 中的终端不再抢别的 pane 的键盘焦点

commit:斜杠菜单由控制面开
- title:
  - ✨ feat(EPY-722): 斜杠菜单由控制面开，触发位只认命令记下的那一位
- 取舍:
  - 段尾取缓冲区末尾不取光标：光标不在末尾时按斜杠，后面的字会算进过滤词并在挑中时被换掉。
- 否定方案:
  - 存清还——先收起已有文字、清空、写斜杠，菜单结束再贴回：Esc 路径跑通过，挑中进子菜单的条目时还得太早，子菜单拿贴回的字当搜索词搜出空；[[seed]] 定不让 Warp 动缓冲区。
  - 由控制面直接叫开菜单、不碰缓冲区——菜单是缓冲区状态的显示结果，框里不以斜杠开头就没有条目可渲染。
- How:
  - EPY-719 的两条补丁经 rebase 摘除，代码存 tag `retired/slash-trigger-EPY-719`——它们从内容里猜触发位，`rfind` 把路径切成一个像命令的短词，正好穿过上游对路径的防线。
- Rules:
  - 触发位随它的斜杠一起作废：斜杠被删或被落地内容盖掉，模型回到上游规则。

commit:为选区返回最近选择时间
- title:
  - ✨ feat(EPY-766): 为选区返回最近选择时间

commit:恢复 fork 的提交前检查
- title:
  - chore: restore fork presubmit checks

commit:Markdown 冒号两侧分色
- title:
  - feat(EPY-770): configurable Markdown colon-side highlighting
- Why:
  - Markdown 字段名与正文同色不利于扫读；颜色需要由配置调整，不能每次调色都重编发版。
- 取舍:
  - 属于字符形状识别，不理解自然语言；键名须以字母或下划线开头，其余只允许字母、数字、下划线、连字符、空格或制表符；裸时间与 `https://` 不命中。
  - 时间排除只覆盖上述边界，不扩展到无空白分隔的 `不并入22:00`。
- Rules:
  - 只处理 Markdown 普通段落 / 列表中的匹配行；代码块与其他语言保留既有高亮，冒号后的内容不跨行。
  - 配置入口为 `code.editor.markdown.colors.light` / `.dark`，字段为 `before_colon` / `after_colon`；复用主题明暗判定与 `settings.toml` 热重载，仅本机保存、不新增云同步。
  - 每行第一个 ASCII 冒号若处于行首或空白分隔的 `H:MM` / `HH:MM` 时间片段中（小时 0–23、分钟 00–59），该行不触发键值分色；`时间: 22:00` 仍按字段冒号正常分色。

commit:排除 Markdown 正文中的时间冒号
- title:
  - 🐛 fix(EPY-770): 排除 Markdown 正文中的时间冒号

commit:Markdown 代码块按语言高亮
- title:
  - ✨ feat(EPY-776): Markdown 代码块按标注的语言高亮
- 取舍:
  - 注入规则顺带覆盖 YAML / TOML 头部元数据与 HTML 块，HTML 块未单独测过。
  - 代码块不做增量解析，每次编辑整块重新解析。
- Rules:
  - 只作用于源码视图（代码编辑器），渲染视图不改。
  - 标注的语言在 Warp 语言表里查不到（含别名归一）时，代码块保持原来的整块字面色。
  - 列表项里的代码块先排除每行前的列表缩进（`block_continuation`）再解析；代码内的其他子节点保留。
  - 颜色取自编辑器同一张配色表，随主题切换重建。

commit:上游新测试补上 EPY-559 新增的字段
- title:
  - ✅ test(EPY-784): 上游新测试补上 EPY-559 新增的字段

commit:Claude Bridge 独立身份
- title:
  - ✨ feat(EPY-911): Add a distinct Claude Bridge identity
- What:
  - agent: 在现有 Warp fork 中提供独立的 Claude Bridge CLI 身份。
- How:
  - agent: 启动 `claude-bridge` 或 `claude-bridge-OpenAI` → 绑定 `ClaudeBridge` 身份，复用 Claude CLI／插件能力，见 [EPY-911 实现](https://github.com/laaaaaaaaaxxxx/warp/commit/de2ce4870ca935f9cc5dad69e6731b46e4a22fd9)。
  - agent: 渲染 Bridge → 使用浅薄荷圆底 `#CFEADE` 与深绿 SVG 芯 `#087D5A`；SVG 为 Warp 内置轮廓的独立副本，仅改填色，见 [Claude Bridge 图形出处](https://github.com/laaaaaaaaaxxxx/warp/blob/master/app/assets/bundled/svg/claude_bridge.source.md)。
- Rules:
  - human: 必须有一个独立的身份，不允许在 Claude 的身份上做任何的更改。

commit:Claude 长回复整条重绘
- title:
  - ✨ feat(EPY-932): 为 Claude pane 报 500 行 PTY，让长回复结束后的重绘覆盖整条
- Why:
  - agent: Claude 2.1.295 起流式期间常把链接降级为 `标签 (url)`，结束后只重绘它认为的那一屏，已滚出可视区的出处永远停在直链。
- 取舍:
  - human: 目前这个状态其实一定程度上能接受，只是会有点噪音
- How:
  - Claude 或 Claude Bridge 的 pane 不在 alt screen → PTY 行数报 500，网格随之扩到 500 行
  - CLI agent 会话开始或结束 → 重报一次尺寸，退出后回到 pane 实际高度
- must never:
  - agent: 在 Warp 侧把纯文本 `‖ (url)` 缩写成 `‖`——Claude 按自己记下的格子位置做差量重绘，宽度一变后续重绘就错位。

commit:Runtime 身份
- title:
  - ✨ feat(EPY-939): 新增 Runtime 运行态身份，状态由运行工具自己上报
- What:
  - agent: 给 make、just 这类运行工具一个通用的 Runtime 身份，运行状态由工具自己上报。
- Why:
  - human: 有的时候我们 Makefile 运行之后，Warp 会直接显示个终端，我们就不知道这东西到底有没有在运行状态
- How:
  - agent: 工具向自己的终端写 OSC 777 `warp://cli-agent`、`agent` 为 `runtime` → 该 pane 挂 Runtime 身份
    -- `prompt_submit` → 运行中；`stop` → 正常停止（绿勾）；`stop_failure` → 故障（红三角）
  - agent: 命令块结束 → Runtime 会话不撤；关 pane 时 Warp 自己删
  - agent: 渲染 → MingCute heartbeat 填充版，只把描边色改成 `#FF0000` 供着色，底色 Flexoki cyan-600 `#24837B`；出处与许可见 [Runtime 图形出处](https://github.com/laaaaaaaaaxxxx/warp/blob/master/app/assets/bundled/svg/runtime.source.md)
- Rules:
  - human: make 的对接很显然是在 make 代码里面的 而非 warp
  - agent: Warp 不按命令名认 Runtime——`make`、`just` 都不进前缀匹配，身份只来自工具发的事件。
- must never:
  - agent: 让 `active_cli_agent` 返回 Runtime——代码审查评论与 diff 上下文会直接写进该 pane 的 PTY，make 退出后就被当成命令打进 shell。

commit:Codex Bridge 独立身份
- title:
  - ✨ feat(EPY-959): 新增 Codex Bridge 独立身份
- What:
  - agent: 在现有 Warp fork 中提供独立的 Codex Bridge CLI 身份。
- How:
  - agent: 启动 `codex-bridge` → 绑定 `CodexBridge` 身份，其余行为分支与 Codex 一致。
  - agent: Codex 插件上报 `codex` → 监听与注册两条路径按 `plugin_agent()` 认到 Bridge 身份上；ClaudeBridge 的 `claude` 同走此路。
  - agent: 渲染 → 浅薄荷圆底 `#CFEADE` 与深绿 SVG 芯 `#087D5A`；SVG 为 Warp 内置 `openai.svg` 的独立副本，仅改填色，出处记在 fork 的 `app/assets/bundled/svg/codex_bridge.source.md`。
- Rules:
  - human: 不过我们确实需要给他一个额外的身份

commit:CLI agent 运行状态
- title:
  - ✨ feat(EPY-983): pane list 报出 CLI agent 的运行状态
- What:
  - agent: `pane list` / `pane inspect` 新增 `cli_agent_status`，报出 pane 上 CLI agent 的运行状态。
- Why:
  - human: 我觉得这个设计是蛮重要的，因为工具应该知道 Agent 当前的状态
- 取舍:
  - human: 我会先承认一点，这属于提前设计
  - human: 我们目前没有什么工具要接上去，未来可能会有
- How:
  - agent: 读 `cli_agent_status` → 取值 `in_progress` / `success` / `failed` / `blocked` / `cancelled`，没有 CLI agent 会话时为 `null`
    -- 未收到插件富事件 → `null`，判据与竖排 tab 徽标同为 `supports_rich_status`
    -- 收到 `session_start`、尚未 `prompt_submit` → 已是 `in_progress`（注册监听时的占位）
    -- `permission_request` → `blocked`，本机唯一能进 `blocked` 的路径
    -- `agent_needs_input` → 交互模式下被丢弃，状态不变；`question_asked` 本机两家插件都不发
    -- agent 在文本里提问后结束本轮 → `stop` → `success`，与做完同态

commit:tab 任意颜色
- title:
  - ✨ feat(EPY-1003): tab 颜色支持任意 #rrggbb，控制面可设可读
- 背景:
  - human: 官方没有合并这个问题，原因不是因为难，是估计他们没想好怎么在 UI 里面展示它。
- What:
  - agent: 引入上游 PR [#16382](https://github.com/warpdotdev/warp/pull/16382) 的 `TabColor`（ANSI 色名或 `#rrggbb`），并补上控制面能设能读的那一跳。
- Why:
  - human: 我们目前有的时候会通过这个颜色来去做一些判定，所以不仅要能够设置，还得能够读
- 否定方案:
  - human: 如果你想塞很多颜色，就得在 UI 里面塞一个颜色选择器，这个复杂多了
- How:
  - agent: 设颜色 → `warpctrl tab color set`、`/set-tab-color`、`appearance.tabs.directory_tab_colors` 三处都收色名或 hex；色名不分大小写，hex 收 `#rgb` / `#rrggbb`
  - agent: 读颜色 → `pane list` / `pane inspect` 的 `color` 回小写色名或小写 `#rrggbb`；`#F80` 写入、读回 `#ff8800`
- Rules:
  - agent: 按颜色做判定时，拿读回的写法比对，不拿写入时的原样

commit:语言服务重启
- title:
  - ✨ feat(EPY-1009): 控制面加语言服务重启
- What:
  - agent: `code.lsp.restart` 按工作区重启全部语言服务。
- Why:
  - human: 有的时候 LSP 会故障，但刷新一下就可以了
- How:
  - agent: `warpctrl code lsp restart --workspace <仓库根>` → 重启该工作区全部服务
    -- 该工作区没有服务 → 回 `missing_target`
    -- 服务正在启动或停止 → 上游 `restart` 跳过这次，只打 debug 日志

commit:文件监听转发
- title:
  - ✨ feat(EPY-1009): 自建版转发磁盘改动给语言服务
- What:
  - agent: OSS 构建强开 `LSPAsATool`，把磁盘改动转发给语言服务。
- Why:
  - agent: pyright 把文件监听交给客户端后自己不看磁盘，Agent 改了没打开的文件，诊断与跳转就停在旧内容，直到重启。
- How:
  - agent: 语言服务启动 → 建仓库监听；磁盘改动按服务注册的模式过滤 → 发 `didChangeWatchedFiles`
- Rules:
  - agent: `LSPAsATool` 只把守这条监听链，上游放进 `lsp_as_a_tool` 特性、默认不开；强开写在 `app/src/bin/oss.rs`，与 `WarpControlCli` 同处。

commit:Makefile 语法高亮
- title:
  - ✨ feat(EPY-1042): 编辑器语法高亮支持 Makefile
- What:
  - human: warp 语法高亮需要支持 makefile
- Rules:
  - agent: arborium 本体留在 2.13.0，make 语法单独取 `arborium-make`

commit:云端构建改用 macos-26
- title:
  - 🔧 chore(ci): 云端构建改用 macos-26 运行环境

commit:斜杠菜单关掉后控制面重开
- title:
  - 🐛 fix(EPY-1056): 控制面按下斜杠时重开被关掉的菜单

commit:撤掉 Makefile 文件名解析测试
- title:
  - ✅ test(EPY-1042): 撤掉 Makefile 文件名解析测试

commit:换终端只在 AI 可用性变化后才广播
- title:
  - 🐛 fix(EPY-1118): 换终端时只在 AI 可用性变化后才广播
- Why:
  - human: 能手动滚轮滑到上面去，但双击后却会自动跳转到底部
- How:
  - agent: 焦点换到另一块终端 → 照旧发布终端状态；组织策略下 AI 能否使用的答案与上次广播相同 → 不广播 `IsAnyAIEnabled`
- Rules:
  - agent: 上游收窄这条广播后，`sync-upstream` 不再 pick 本条；来龙去脉见 [[warp]] E-40

commit:云端构建上限放到 4 小时
- title:
  - 🔧 chore(EPY-1118): 云端构建上限放到 4 小时
- Why:
  - agent: 无缓存又碰上慢机器，编到 2 小时上限被取消、没有产物

commit:引入路径跟上上游删掉的 re-export
- title:
  - 🐛 fix(EPY-1200): 引入路径跟上上游删掉的 re-export
- What:
  - agent: 同步到上游 `fe7a4ccb4`（2026-12-07）后，上游 `82e414a95` 删掉跨 crate 的便捷 re-export，补丁里 3 处引入解析不了、9 处 `AnsiColorIdentifier` 引入不再被用到，本条统一改到上游路径。

commit:控制面动作总数断言
- title:
  - ✅ test(EPY-1200): 控制面动作总数断言改为 107
- What:
  - agent: `capabilities_advertises_the_complete_catalog` 写的 91 落后于补丁实际登记的动作数，同步前就失败；上游前后都是 84 个，多出的 23 个全部来自补丁。

commit:后台 shell 列表
- title:
  - ✨ feat(EPY-1200): 竖排 tab 与悬停详情列出 CLI agent 的后台 shell
- What:
  - agent: Agent 答完、它启动的后台 shell 还在跑时，竖排 tab 分支行挂灰色终端图标加个数，悬停详情列出每个 shell 的说明与命令。
- Why:
  - human: 专门解释 agent 还在线但是对话已经停了，他开了shell
  - human: 有的时候 shell 它一启动就启动非常长的时间，如果我不过去看一眼它到底在启动什么的话，那可能等半天都没有一个结果
- 否定方案:
  - human: 后台 shell 运行态（绿色终端角标）——我们现在这个之前那个warp 标识符，我感觉可以删掉了，因为这属于双重事实源
  - human: 绿色的 ×N——×N 简写 不应该用绿色  太显眼
  - human: 借用上游的 WaitingForEvents——专门解释 agent 还在线但是对话已经停了，他开了shell
- How:
  - agent: 插件 `stop` 到达 → 状态照常进 `Success`；列表何时更新见 `commit:后台 shell 列表由插件决定`
  - agent: 总览 → 紧凑模式分支行右端，`Icon::Terminal` 10.5 号、最淡文字色，与数字等高；个数 10 号中等字重、次一级文字色；列表为空不画
  - agent: 细节 → 悬停详情在提问行下方加独立分区：分隔线、`Background shells · N`，每个 shell 说明一行（12 号主文字色）、命令首行一行（10 号等宽、次一级文字色）；说明为空只画命令
  - agent: 通知 → 不为后台 shell 改文案，见 `commit:删去通知正文`
- Rules:
  - human: x 这个字多余
  - human: 终端的那个符号有点太显眼了 数字 1 有点太薄
  - agent: 后台 shell 只来自会话上下文里这一份列表，状态枚举不表达它
- tests:
  - agent: [[MiniPC]] 上 `cargo nextest run -p warp --lib cli_agent_sessions` 188 个全过，含新增 3 个：带列表的 `stop` 进 `Success` 并存下列表、旧插件不带字段时列表为空、`prompt_submit` 清空列表。
  - agent: `cargo check -p warp --bins --features gui` 与 `cargo check -p warp -p warp_tui --tests` 通过、无警告；改动文件 rustfmt 无差异。
  - agent: [[MiniPC]] Xvfb 实跑，隔离 profile `WARP_DATA_PROFILE=epy1200`，PATH 里的假 `claude` 按插件信封发 `prompt_submit` → `stop`（带 `background_shells`）：分支行右端出现灰色终端图标加 1 / 1 / 3，角标为绿勾；悬停 EPY-1206 显示 `Background shells · 1` 分区，说明一行、命令首行一行。

commit:warp-oss 入口的 FeatureFlag 路径
- title:
  - 🐛 fix(EPY-1200): warp-oss 入口改从 warp_features 引入 FeatureFlag
- What:
  - agent: 上游 `82e414a95` 之后 `warp_core::features::FeatureFlag` 不再公开，`app/src/bin/oss.rs` 的三处强开改走 `warp_features::FeatureFlag`；同步后只跑过 `cargo check --tests`，云端构建才撞出。

commit:接入 runner-retry
- title:
  - 🔧 chore(EPY-1200): 云端构建的自动重跑改接 runner-retry 通用版
- What:
  - agent: 新增 `.github/workflows/rerun-unacquired.yml`，定时调用 runner-retry 仓库的 `mirai.md` 的通用重跑，同时删去 `commit:云端构建自动重发` 加的 `retry-oss-build.yml`。

commit:后台 shell 列表由插件决定
- title:
  - 🐛 fix(EPY-1200): 后台 shell 列表只随插件上报更新
- What:
  - agent: Warp 不再自己判断后台 shell 列表何时失效，只存插件最后一次上报的那份；任何事件都能带 `background_shells`。
- Why:
  - human: 进程已经显示有了，但是我一给你发消息 shell 会被清掉
  - human: 为什么我们不把这个功能变成一个开放能力，然后走 Warp 的通知插件呢？这样就不用每次改完之后，连逻辑都要改云端了
- 否定方案:
  - agent: 只删 `prompt_submit` 清空列表的那一行——何时更新仍写死在 Warp，下次改还要发云端
  - agent: Warp 照旧清空，由插件在发消息后补发——两边都在管同一份列表
- How:
  - agent: 事件带 `background_shells`
    -- 有内容 → 整份替换，并刷新界面
    -- `[]` → 清空，并刷新界面
  - agent: 事件不带 `background_shells` → 列表不动
  - agent: 只报列表、不动状态也不弹通知 → 用 Warp 不认识的事件名带上 `background_shells`
- Rules:
  - agent: 插件答完且没有后台 shell 时必须报 `[]`，不带等于「没变」
  - agent: 图标与悬停分区的样式仍在 Warp，改它们要发云端
- tests:
  - agent: [[MiniPC]] 上 `cargo nextest run -p warp --lib cli_agent_sessions` 189 个全过；`commit:后台 shell 列表` 的 3 个测试换成 4 个：新列表整份替换、`prompt_submit` 不带列表时保留、`[]` 清空、陌生事件名更新列表并刷新界面而状态不变。
  - agent: `cargo check -p warp --bins --features gui` 与 `cargo check -p warp -p warp_tui --tests` 通过；改动文件 rustfmt 无差异。

commit:闪电与通知正文
- title:
  - ✨ feat(EPY-1200): 有服务的后台 shell 挂闪电，通知正文由插件给出
- What:
  - agent: 后台 shell 里有服务时，竖排 tab 的终端图标左边多一个闪电；完成通知的正文改用插件给的，后者已由 `commit:删去通知正文` 撤回。
- Why:
  - human: 开了端口的话，我基本上就能判定这个东西可能是挂在后台常驻的
  - human: warp 开放 能力 编排走warp 通知桥架 构建只做一次
- 否定方案:
  - human: 总览写端口号——我不觉得要显示端口 用标示符吧
  - human: 没有 shell 也单独显示服务——我觉得这没有必要 shell 有就展示
  - human: 悬停详情显示服务地址——看完了，建议不改详情页
  - agent: Warp 自己查端口——判断写进 Warp，改一次构建一次
- How:
  - agent: `background_shells` 任意一条 `is_service` 为真 → 终端图标左边画 `Icon::Lightning`，7.5 号、与终端图标同为最淡文字色，间距 6；个数仍是 shell 总数
  - agent: 怎么判定服务，见 claude-code-warp 仓库的 `mirai.md` `commit:服务标记与通知正文`
- Rules:
  - human: 这个符号太显眼了，不太好
- tests:
  - agent: [[MiniPC]] 上会话与通知相关的 205 个测试全过，含新增的通知正文测试：带 `completion_message` 时照用，不带时为 `Task completed.`。
  - agent: `cargo check -p warp --bins --features gui` 与 `cargo check -p warp -p warp_tui --tests` 通过；改动文件 rustfmt 无差异。
  - agent: [[MiniPC]] Xvfb 按两倍像素实跑，假 `claude` 发事件：没有 shell 不画；1 个任务只有终端图标加 1；1 个服务为闪电加 1；服务与任务各 1 为闪电加 2；服务在跑时再发 `prompt_submit`，状态进运行中，闪电与个数都在。
  - agent: 2026-12-10 [[mac]] 换装 build `20261210.045744` 后，人逐项看过并通过：发消息时闪电与个数不消失、只剩服务为闪电加 1、不带端口的 shell 没有闪电、悬停列出每个 shell。

commit:删去通知正文
- title:
  - 🔥 fix(EPY-1200): 删去插件给出的通知正文 completion_message
- What:
  - agent: 协议、事件与会话上下文删去 `completion_message`，`agent_management_model` 恢复成 `commit:后台 shell 列表` 之前的原样。
- Why:
  - human: 通知正文是指什么东西？
  - agent: 它只进 Warp 应用内的弹窗与通知列表，`show_agent_notifications = false` 时两处都不显示；macOS 系统通知用的是提问与回答。
- 取舍:
  - agent: 只推源码、不为它构建；[[mac]] 上的 `b2eef9f` 仍认这个字段，但插件已不再发，走默认文案。
- tests:
  - agent: [[MiniPC]] 上会话与通知相关的 204 个测试全过；两项 `cargo check` 通过；改动文件 rustfmt 无差异。

commit:编辑器设置未注册时用默认配色
- title:
  - 🐛 fix(EPY-1209): 编辑器设置未注册时冒号分色用默认配色
- Why:
  - agent: TUI 的轻量测试夹具不注册编辑器设置，直接读会 panic。

commit:文件树刷新
- title:
  - ✨ feat(EPY-1185): 控制面加文件树刷新，从磁盘重扫仓库
- What:
  - agent: `code.project_explorer.refresh` 丢掉仓库的文件索引，从磁盘重扫。
- Why:
  - human: 我的建议不是让代码自动去做这件事情，而是给一个能力 出现了之后，调用这个能力 这样也方便我们测试
- 否定方案:
  - human: 重进时发现根目录丢了就自动重扫——如果一个东西反复修没有修好的话，就证明它的问题比我们想的可能还要复杂
- How:
  - agent: `warpctrl code project-explorer refresh --workspace <仓库内路径>` → 丢掉索引后重扫
    -- 路径不在 Warp 打开过的 git 仓库里 → 回 `missing_target`
    -- `ok` 只表示已受理；扫完时日志记 `Successfully indexed repository: <路径> with <N> files`
- Rules:
  - agent: 只调上游现成的移除与建索引入口，索引代码一行不改。
- tests:
  - agent: [[MiniPC]] Xvfb 隔离实例上，`wt remove` 与 `git worktree remove` 两种坏法调用后都恢复，之后新建的文件自动出现，展开的目录保持展开。
  - agent: [[mac]] 换装 build `20261210.141931` 后，对正常的 worktree 调用，1 秒后日志记下重扫完成。

commit:自动重跑改为构建发起时守候
- title:
  - 🐛 fix(rerun-unacquired): 云端构建一发起就守着，不再靠定时
- What:
  - agent: `rerun-unacquired.yml` 改为 `build-warp-oss` 发起时触发，由 runner-retry 仓库的 `mirai.md` 守到全部任务分上机器为止。
- Why:
  - agent: 每 20 分钟一次的定时上线 11 小时，GitHub 一次都没触发。

commit:项目树选中
- title:
  - ✨ feat(EPY-1229): pane inspect 交出项目树里选中的路径
- How:
  - agent: 本 tab 的树可见 → 选中项的本机路径；左栏关着、不在 Project Explorer、后台 tab、远端根 → `null`
- tests:
  - agent: [[MiniPC]] 上 file_tree view 与 local_control 共 54 个测试全过，含新增的可见时交路径、隐藏后为 `null`；`cargo check -p warp --bins --features gui` 通过。
  - agent: [[mac]] 换装 build `20261212.134546` 后，开项目树时当前 tab 报 worktree 根路径、其余 3 个 tab 为 `null`；关左栏后 4 个 tab 全为 `null`。

commit:Hermes 事件与头像
- title:
  - ✨ feat(EPY-1224): 接收 Hermes 的事件，头像改读约定位置的本地文件
- What:
  - agent: Hermes 的 `warp://cli-agent` 事件不再被丢弃，竖排 tab 与通知记在 Hermes 名下；任何 CLI agent 都能在约定位置放头像。
- Why:
  - human: 有一点很关键：它的优点在于插件改动不需要每次构建，而 Warp 只需要开放标准能力
  - agent: Hermes 不在支持名单里，hook 只能借 grok 的名字发，与真正的 Grok 同开时分不清是谁答完了。
- How:
  - agent: 收到 Hermes 事件 → 走默认监听器；`is_agent_supported` 改由 `create_handler` 推出，写法同上游 [#16187](https://github.com/warpdotdev/warp/pull/16187)
  - agent: 画 CLI agent 图标 → 读 `~/.warp-oss/cli_agents/<命令名>/avatar.svg`
    -- 读到 → 原色画成圆形头像，状态角标照旧
    -- 读不到 → 品牌圆
  - agent: 换头像 → 替换文件后重启 Warp；文件按路径缓存、不监听改动
  - agent: Hermes 的 hook 与头像文件归 agentic 的 `hermes_warp`
- Rules:
  - agent: 上游合并 #16187 后，`sync-upstream` 不再 pick 监听器那一半
- tests:
  - agent: [[MiniPC]] 上 cli_agent 与 icon_with_status 相关 277 个测试全过，含新增的 `hermes_structured_events_pass_support_gate_and_are_forwarded`；`cargo check -p warp --bins --features gui` 通过；clippy 只剩既有的 `pane_group` 重复 `#[allow]`。
  - agent: [[MiniPC]] Xvfb 隔离实例，假 `hermes` 发事件：竖排 tab 画出约定位置的头像，运行中、等待授权、完成三种角标都在；`stop` 带提问时收件箱标题是提问、不带时是 `Hermes completed`；dunst 收到 blocked 与 finished 两条桌面通知。
  - agent: [[mac]] 换装 build `20261214.031536` 后，真实的 Hermes 窗口收测试事件：面板一直是 Hermes，状态依次为运行中、等待授权、完成；头像没有加载失败的记录。

commit:定时唤醒标识
- title:
  - ✨ feat(EPY-1272): 有定时唤醒的 Agent 会话在竖排 tab 挂渐隐钟
- What:
  - agent: Agent 答完、它定的唤醒还没到点时，竖排 tab 分支行挂渐隐钟，悬停详情列出每个唤醒的提示词与时间。
- Why:
  - human: 要是没有标识符的话，可能就会觉得它挂在这里一动不动
- How:
  - agent: 事件带 `scheduled_wakeups` → 更新规则同 `commit:后台 shell 列表由插件决定`；状态不受它影响，答完照样是完成
  - agent: 总览 → 闪电左边画 `Icon::ClockFading`，8 号、与闪电同色；没有后台 shell 时单独出现
  - agent: 渐隐钟取自 Lucide，只把描边色改成 `#FF0000` 供着色；出处与许可见 fork 的 `app/assets/bundled/svg/clock-fading.source.md`
  - agent: Claude 报什么，见 claude-code-warp 仓库的 `mirai.md` `commit:定时唤醒上报`；agy 由 `~/.gemini/config/warp/warp-notify.py` 报
- 取舍:
  - agent: Codex 的 `clock.sleep` 在回合内等，状态本来就是运行中，不报。
- Rules:
  - human: 我感觉这个图标有点大了，相对于另外两个
  - agent: 不用 `session_cron_count` 报定时器——它大于 0 时会话停在运行中，EPY-1230 因此停报
- tests:
  - agent: [[MiniPC]] 上会话相关 192 个测试全过，含新增 2 个：带唤醒的 `stop` 进完成并存下列表、`prompt_submit` 不带列表时保留；`[]` 清空。
  - agent: `cargo check -p warp --bins --features gui` 与 `cargo check -p warp -p warp_tui --tests` 通过；clippy 只剩既有的 `pane_group` 重复 `#[allow]`。
  - agent: [[MiniPC]] Xvfb 按两倍像素实跑，假 `claude` 发事件：只有唤醒时渐隐钟单独出现；唤醒加服务加 2 个 shell 为渐隐钟、闪电、终端图标加 2；没有唤醒不画；再发 `prompt_submit` 时渐隐钟保留；悬停列出每个唤醒；报 `[]` 后图标消失。

commit:OSC 8 flag
- title:
  - oss: enable OscHyperlinks feature flag in OSS build
- Why:
  - 上游 `3a7d1897`（2026-07-31，PR [#14609](https://github.com/warpdotdev/warp/pull/14609)「Promote FeatureFlag::OscHyperlinks to Stable」）把 `osc_hyperlinks` 并进 `app/Cargo.toml` 的 `default` 集合——官方所有通道默认开，2026-07-17 定下的退役判据兑现，继续强开无收益（EPY-516）。
- 取舍:
  - 2026-08-15 22:21 换装的 `WarpOss.app`（build `20260815.142108`，head `877616ae`）仍带此补丁，下一次换装之前 Mac 上跑的还是旧行为。
- How:
  - `sync-upstream` 重放时不再 pick，range-diff 记 `<`；`oss-custom` 已在 `858fb86a` 落定，`app/src/bin/oss.rs` 只余 `WarpControlCli` 与 `SshRemoteServer`

commit:分屏继承远端会话
- title:
  - ✨ feat(terminal): 分屏继承远端会话，复用父 pane 的 ControlMaster
- Why:
  - 买到的只有 3 秒，卖掉的是身份：EPY-539 脚本路早已交付同一终态且产出的 pane 带完整远端身份，而本补丁不发 `SSH` hook，`remote_host_id` / `remote_host_label` 恒 null。
  - 18 处强制修改点跨 3 个 crate，每次 `sync-upstream` 都要重放并人工确认，是永久边际成本。
- 取舍:
  - 2026-08-15 23:01 曾出云端产物并换装到宿主，故下一次换装之前 Mac 上仍带着它：远端分屏仍产出无身份 pane，Cmd+O 仍会挂，karabiner 那半仍空转。
- How:
  - 不 revert、不再出构建 → `oss-custom` 上的 `877616ae` 原样留着，下次 `sync-upstream` 不再 pick，range-diff 记 `<`

commit:工具面板悬停自动收展
- title:
  - ✨ feat(workspace): 工具面板悬停自动收展
- Why:
  - 「展开瞥一眼即收」是高频场景，而快捷键是「按 → 看 → 按」、hover 是「拉过去 → 等展开 → 看 → 拉回来 → 等收」，把一次瞥视变成强制往返——与 Dock 位置、触发带宽度、延迟取值均无关，是方案形状本身。
  - 原始动机「面积税」由 `Cmd+\` 手动开关已解决，hover 的增量价值仅「省一次按键」，实测为负。
- How:
  - 已从 `oss-custom` 移除（分支回退至 `963a8dbf`），后续 rebase 不会再为它解冲突——它改的 `workspace/view.rs` 是热文件，留着等于每次同步白付一次冲突账
  - 代码存于 tag `retired/hover-peek-EPY-482`（`oss-custom` 每次同步重写历史，drop 后的 commit 终将被 GC，唯 tag 不随 rebase 消失）
  - 要重建 → `git cherry-pick` 该 tag 的两条 commit，须成对
- Rules:
  - 只在工作流转向指针主导、或出现「文件树需长时间常读」的用法时才重启；上游 [#9169](https://github.com/warpdotdev/warp/issues/9169) 落地则直接用原生，不重启。

commit:surface 宽度
- title:
  - ✨ feat(warpctrl): surface.resize 按 surface 名设面板宽度
- Why:
  - 它对着的需求是从一次现象反推出来的，真正要的「给单个 pane 定绝对宽度」已由 `commit:pane 绝对宽度` 交付。
  - 合入后从未被真实使用过一次，而每条补丁在每次 `sync-upstream` 都要重放并人工确认，账上多一条即永久的边际成本。
- 取舍:
  - 曾出过云端产物（run `31457596461`）并换装到宿主，故在那之后的下一次换装之前，宿主上运行的 app 仍带着它。
- How:
  - `git revert`（`160e6432`，9 文件 `−127/+2`，动作计数断言随之回到 86）——不走 rebase 抹除，它底下压着主线的两条 commit

commit:云端构建自动重发
- title:
  - 🔧 chore(EPY-1200): 没分到 macOS 机器时由定时任务自动重发云端构建
- What:
  - agent: 加过只盯 `build-warp-oss` 的 `retry-oss-build` 工作流，没分到机器时在 `oss-custom` 上重新发起一次构建。
- How:
  - agent: 下一条 `commit:接入 runner-retry` 删去该文件，逻辑转到 runner-retry 仓库的 `mirai.md`；两条都留在 `oss-custom` 上，`sync-upstream` 照序重放，结果等价

---

*首次记录：2026-06-18*
*事件驱动对账，不做定性。*
