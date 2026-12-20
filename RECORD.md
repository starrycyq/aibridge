# aibridge · 开发纪实

> 本文记录 aibridge（原 cortex 双线：Go 原型 + Rust 重写）的完整过程：库思维的起点、通用幻觉的破灭、开源前的实测修复与全量审查。
> 它是 lab 合集的档案卡之一。

---

## 一、起点：库思维

aibridge 的起点不是"做一个网关产品"，是一个朴素的重复痛点：**每次做 AI 应用都要重写一遍同样的 agent 模块**。我想专门写一个模块，让桌面上那些私有的应用都能通过它获得 agent 能力——"一应用一模块"的库思维。

那个时候我还发现：让通用 agent 做受限的事是有边界的——LLM 只能输出代码文本，真正执行要靠外部工具（有了 ffmpeg，LLM 才有了组装视频的能力）。后来每个 agent 工具的安装包都开始自带基础工具。结论：**把确定性事情做成 CLI 应用、暴露命令，让通用 agent 直接调用，可能更稳当**——这条直觉后来在 simpleai 和 opengenerate 反复被验证。

## 二、cortex_go：最早的形态

最早那遍是 Go：网关 + 聊天客户端，从"一应用一模块"的库思维出发。它还有一个隐藏依赖：`filetools.exe`（外部 Rust 二进制）——工具能力并不在自己手里。这让它**无法独立复现**：离开那个私有 exe 就跑不起来。这是它不适合作为开源主体的直接原因（构建通过：`go build ./...`）。2026-12 已删除。

## 三、cortex_rs → aibridge：同一设计，换一门语言

为什么又用 Rust 写一遍？还是库思维：想着开源出去，不同语言的人都能用到这个库。

Tauri UI 是我主导设计、AI 执行的，验收标准其实就是"我看着还行"，并没有深入。

2026-12 改名：cortex_rs → aibridge，四个 crate 同步改名（cortex-core → aibridge-core、cortexd → aibridged、cortex → aibridge、cortex-ui → aibridge-ui）。

## 四、开源前四问：通用幻觉的破灭

我真的认真考虑把 cortex_rs 开源的时候，开始拷问自己四个问题：**它是什么？它解决什么？怎么解决的？我自己用过吗？**

刨析到最后发现通用真的很难——最基本的，我自己都没有那么多 API 额度，连我自己都没办法把它的所有功能都跑一遍。这四个问题问倒了整个"通用 agent 平台"的设想。

## 五、2026-12：开源前实测修复 + 全量审查

按"demo 可跑、无明显错误"的标准实测，修掉两处硬伤：

1. **流式按 TCP 包解析 SSE（真 bug）**：`openai_compat.rs` 对每个 `bytes_stream` 分片单独 `lines()`，JSON 被切包就整段丢弃——长回答随机少字。改为 `Arc<Mutex<BytesMut>>` 跨包缓冲、按行解析。
2. **UI 下发的 `provider:*` 原样发给上游（真 bug）**：模型下拉只能拿到 "provider:*" 占位，上游收到 `model:"*"` 必然失败。新增 `providers::default_model()` 默认模型表，服务端 `expand_model_label` 把 `provider:*` / 裸 provider 展开为真实模型名。
3. 实测更正一处审计误判：daemon 的 `/agent` 端点其实**已正确**从 key_store 取配置（此前记的"绕过 key_store"是 CLI `cortex run` 路径的问题，CLI 无守护进程时只能靠环境变量，属可接受设计）。

随后做了一轮全量审查，逐 provider 核查接口地址、请求格式、响应解析，发现并修复 9 个问题：

**严重（功能性 bug）**：
1. 四个 provider 的 streaming 没做跨包缓冲（anthropic/gemini/mistral/client daemon）——跟 openai_compat 修过的同类 bug，全部补齐
2. aws.rs 的 SigV4 签名是假的（只返回 Bearer token）——实现真实 SigV4 签名（hmac + sha2）
3. server.rs daemon 模式 tools/temperature/max_tokens 不传给 provider——补齐请求体解析和转发

**中等（潜在 bug）**：
4. anthropic.rs 多条 system 消息只取最后一条——改为合并
5. anthropic.rs streaming 忽略 tool_use 增量——补 ContentBlockStart 发 tool_call 开头、ContentDelta::InputJson 发参数增量
6. gemini.rs system_instruction 带 role="user"——去掉 role（Gemini API 不应有 role）
7. gemini.rs finish_reason "TOOL_CALLS" 永不命中——改为检测 functionCall part 判定
8. 所有 provider HTTP Client 没有 timeout——全部加 120s timeout

**轻微**：
9. CORTEX_DAEMON 环境变量名漏改——改为 AIBRIDGE_DAEMON

随后实测 agent 循环，发现并修复：
10. **runner.rs 创建 provider 时用 `ProviderConfig::default()` 忽略 client 配置**——agent 循环拿不到 API key，改为 `client.get_provider()` 从 client 配置取
11. **CLI `-m` 参数冲突**（model 和 max_turns 抢同一个短选项）——max_turns 改为 `-t`
12. **三个 daemon env var 测试并行竞态**——合并为一个测试

新增功能：
- **上下文自动压缩**：agent 循环每轮检查 messages token 估算，超 4000 阈值时保留 system + 首条 user + 最近 8 条，中间折叠成摘要（截断到 2000 字符），避免长对话超 token 限制
- **新增 Agnes AI provider**：base URL `https://apihub.agnes-ai.com/v1`，OpenAI 兼容，已加入 provider 表和 default_model

**最终实测（2026-12-07）**：

| 项 | 结果 |
|---|---|
| `cargo check --workspace` | 通过（4 个 crate） |
| `cargo test -p aibridge-core --lib` | 101 全部通过（含 3 个压缩测试） |
| `cargo test -p aibridged --lib` | 28 全部通过 |
| agent 循环实测（Agnes AI） | 通过，LLM 正常返回 |

## 六、留下什么

- cortex_go 的 provider 配置表（34 家 base_url 与模型清单）——已迁入 aibridge-core，双线里唯一值得复用的资产；
- "开源前四问"的方法论——它问倒了通用设想，也适用于任何"我想开源这个"的时刻；
- 一条教训：**库思维的代码，换语言重写一遍不会自动变成产品；"我自己用过吗"是最狠的验收标准。**

## 七、2026-12-20：能用了——CLI 默认走 daemon + ctx 命令

真实使用场景倒逼的一次收口：key 配一次，调用方（agent、流水线）永远不碰 key。

- CLI 的 chat/stream/run 默认 `auto_daemon()`：发现 daemon 就自动转发（key 从 keys.json 取），没发现就给可执行的报错提示；`--direct` 逃生舱直连 provider
- 新增 `aibridge ctx`：一行交付全部上下文（daemon 地址、已配 provider 脱敏清单、默认模型、调用示例）；`--shell` 输出可直接 source 的 export 片段
- daemon 模式的 HTTP 客户端无条件绕过系统代理（本地请求不该走代理）
- 开源前准备：README、LICENSE（MIT）、CI（fmt + check + test）
- CI 过程中修掉的问题：ctx 两处借用错误（url/p move 后借用）、merge_tags 补齐 base 内部去重（集成测试此前从未跑过，此前"全绿"只覆盖 --lib）
- 子智能体审查抓出 4 个真问题（--direct 失效、/keys 解析错误、no_proxy 静默失效、CORTEX_DAEMON 残留），全部修复后才推送

最终实测（2026-12-20，CI）：fmt ✓、check ✓、test 全过（core lib 101 + CLI 3 + 集成 11）。

## 八、2026-12-20：图像 + 视频能力 + daemon 常驻

从"agent 一行直达 LLM"延伸到"一行直达图像/视频"，并把 daemon 做成常驻。

- **探测先行**：先打真实 API 探测端点形态再写代码——图像 `/v1/images/generations`（OpenAI 兼容，同步返回 URL）；视频 `/v1/videos`（mode 必填，枚举值 `text`；异步提交 + 轮询）。没有靠猜
- **core**：新增 `ImageProvider` / `VideoProvider` trait（与 AudioProvider 平级）、`AgnesImageProvider` / `AgnesVideoProvider`、`default_media_model()`；CLI `image generate` / `video generate`；daemon 路由 `/v1/images/generations`、`/v1/videos`、`/v1/videos/:id`——key 依旧集中在 daemon
- **daemon 常驻**：`daemon install --exe <路径>` 在启动文件夹放 bat（开机自启），`daemon uninstall` 移除；不用每次手动起 daemon
- **CI 迭代修掉的问题**：trait 导入缺失 ×2、as_object() Option/Result 混淆、测试 config move、video 默认 mode、--size 参数缺失——全部是实测/CI 暴露后修的，没有一次裸推
- **实测结果**：图像生成完整通过（真 key → 真 PNG 968KB 下载到本地）；视频链路全通（提交→错误干净回传），但 agnes 账号视频额度耗尽（$0 剩余）+ 2.5-flash 队列满——账户级限制，代码侧无问题；daemon install 验证通过

## 九、2026-12-20：接入魔搭 ModelScope（第二家 provider）

用户提供两个 `ms-` key（魔搭）。探测结论与接入：

- **文本**：`api-inference.modelscope.cn/v1` OpenAI 兼容。但**模型是特定列表**——大部分模型报 "no provider supported"，实测可用的如 `XingChen-AGI/Xing4.0-29B-A4B`（星辰语义大模型，中电信人工智能科技有限公司）、`Shanghai_AI_Laboratory/Intern-S2-Preview`。注册为 OpenAI 兼容 provider，默认模型用实测可用的那个
- **生图**：`/v1/images/generations` 提交返回 task_id，异步任务轮询 `/v1/tasks/{id}`（头 `X-ModelScope-Task-Type: image_generation`）；最终 `output_images` 在**顶层**（不是 outputs 内层——文档示例与实测不一致，按实测来）；免费额度排队慢，单次 5-10 分钟，轮询超时 600s + SUCCEED 后重试兜底（状态翻转与图片字段间有极短竞态）
- **多 provider 共存**：key 配几家走几家，调用时 `-m <provider>:<model>` 指定；ctx 输出脱敏清单
- **CI 迭代修掉的问题**：output_images 解析位置（顶层 vs outputs）、轮询超时太短（180→600s）、SUCCEED 竞态重试——都是实测暴露的

## 十、2026-12-20：定位回归单次调用 + 平台注册表扩充

- **去掉 agent 循环**：用户拍板——这个工具的最大价值是单次调用、key 集中、上下文拼接由调用方（agent/流水线）自己做好。删掉 `run` 命令、`agents/` 整个模块（约 2000 行）、`tools.rs` + `toolkits/`（只被 agent 用）、daemon 的 `/agent` 路由。仓库从「LLM 客户端 + agent 框架」回归为「薄的单次调用网关」——正是 RECORD.md 第一条教训的自我纠正
- **平台注册表**：补 volc（火山方舟）、hunyuan（腾讯混元）、teleai（天翼）三家 OpenAI 兼容网关（base_url + 环境变量名），默认模型为常见猜测值，**待 key 实测校准**；智谱、阿里百炼（tongyi）原本就在注册表里
- **设计决策**：没有 key 的平台（kimi 等）保留注册表现状，不硬做；图像/视频后续按「通用同步层 + 通用异步层」两层抽象参数化，避免每加一家写一个 provider

## 十一、2026-12-20：接入阿里百炼（tongyi，第三家 provider）

用户提供百炼 key + 模型清单（glm-5.4、deepseek-v4.1-flash-1214、decision-model 文本；qwen-image-2.1-pro 生图；多个语音模型）。

- **文本**：`dashscope.aliyuncs.com/compatible-mode/v1` OpenAI 兼容，`glm-5.4` / `deepseek-v4.1-flash-1214` 实测可用；默认模型从 qwen-plus 校准为 glm-5.4
- **生图**：兼容端点 `/v1/images/generations` 是 404——百炼生图走 DashScope 原生端点 `POST /api/v1/services/aigc/multimodal-generation/generation`（**同步**，qwen-image 系列），请求体是 messages 结构（不是 prompt 直传），响应 `output.choices[0].message.content[0].image` 为 URL——实测秒级到分钟级返回
- **教训**：探测顺序很重要——先兼容端点（404）→ 官方文档 V1 异步端点（url error）→ V2 文档发现 multimodal-generation 同步端点才对。文档示例与模型实际支持不一致时，以实测为准

## 十二、2026-12-20：接入天翼 teleai（第四家 provider）+ 百炼语音

用户提供天翼 key。探测结论：

- **文本**：`api-maas.teleai.com.cn/v1` OpenAI 兼容。模型列表含 `xing4.1-preview`（星辰语义大模型，中电信人工智能科技有限公司）、`xing4.0-29b-a4b`、`xing4.0-29b-intent`（文本）；`xing-vl2.0`（视觉，走 chat/completions 带图片）；`Xing-Video2.1`（视频，协议 `video_synthesis`）。实测 `xing4.1-preview` 文本 chat + `xing-vl2.0` 视觉均通过；默认模型校准为 `xing4.1-preview`
- **视频**：`Xing-Video2.1` 端点文档找到——`POST /v1/services/aigc/video-generation/video-synthesis`（异步任务 + 轮询 `/v1/tasks/{id}`），已接入 `TeleaiVideoProvider`；视频 URL 需拼接 `https://api-maas.teleai.com.cn/aipaas-file/lm` 前缀下载；实测视频生成成功（2.4MB 真 MP4）；修复 daemon 视频轮询路由硬编码 agnes 的问题（改为 `/v1/videos/:provider/:id`）
- **百炼语音**（同批完成）：ASR `paraformer-v2` 异步 HTTP 任务流实测通过（正确转写示例音频）；TTS `sambert` WebSocket 协议按官方文档实现（task_group/task/function、streaming=out、参数在 parameters），协议正确（task-started 事件收到）但免费额度耗尽（AllocationQuota.FreeTierOnly）

## 十三、2026-12-20：接入火山引擎 volc（第五家 provider）

用户提供火山引擎 key + 模型清单（DeepSeek-V4.1-Flash、DeepSeek-V4.1-Flash经济版、DeepSeek-V4-Pro正式版、GLM-5.3-Flash）。

- **文本**：`ark.cn-beijing.volces.com/api/v3` OpenAI 兼容。模型列表 47 个，实测四个目标模型全通：`deepseek-v4-1-flash-261214`、`deepseek-v4-1-flash-economy-261214`、`deepseek-v4-pro-ga-260813`、`glm-5-3-flash-260828`；默认模型校准为 `deepseek-v4-1-flash-261214`
- **教训**：用户给的模型名是控制台显示名（DeepSeek-V4.1-Flash），API 实际 ID 是 `deepseek-v4-1-flash-261214`——必须拉 `/v1/models` 列表拿真实 ID

## 十四、2026-12-20：接入讯飞星火 xfyun（第七家 provider）+ 智谱 GLM 校准

- **智谱 GLM**：用户提供 key，实测 `glm-4.7-flash` chat 通过；默认模型从 glm-4-flash 校准为 glm-4.7-flash
- **讯飞星火**：用户先给 WebSocket 类型 key（Key+Secret），HMAC 签名试了 8 种变体均 401；后给 MaaS 平台 key（`ak-` 前缀），`maas-api.cn-huabei-1.xf-yun.com/v2/chat/completions` Bearer 认证实测通过——key 类型决定认证方式（WebSocket 用 HMAC 签名，MaaS 用 Bearer）；注册表补 xfyun 条目（base_url + 环境变量名 + OPENAI_COMPAT_PROVIDERS），CLI 实测 `xfyun:spark-x2.6-4b` 返回「2」

## 十五、2026-12-20：接入腾讯混元 hunyuan（第八家 provider）

用户提供腾讯混元 key + 端点 `tokenhub.tencentmaas.com/v1`（非注册表里的 `api.hunyuan.cloud.tencent.com`）。实测 `hy4-flash` chat 通过；注册表 base_url 校准 + 默认模型校准为 `hy4-flash`；CLI 实测 `hunyuan:hy4-flash` 返回「2」

> AI生成
