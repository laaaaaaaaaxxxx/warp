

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
  - `workflow_dispatch` 手动触发 `build-warp-oss.yml`，`mac` 选机器：等得起用 `macos-26`（免费），等不及按 [[github_actions]] E-02 的顺序选（每月有免费额度）→ 出 `WarpOss.app`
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

---

*首次记录：2026-06-18*
*事件驱动对账，不做定性。*
