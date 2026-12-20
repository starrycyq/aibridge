# aibridge

统一 LLM 客户端：一个库、一套 CLI、一个本地守护进程、一个桌面 UI，对接 30+ 家模型提供商。

核心设计：**key 集中在守护进程里，调用方（脚本、agent、流水线）永远不需要碰 key。**

```
应用 / agent / 流水线
        │  一行命令或一个 HTTP POST（零 key）
        ▼
   aibridge CLI / daemon HTTP API
        │  从 keys.json 取 key
        ▼
   30+ 家 LLM 提供商
```

## 为什么不是"又一个 OpenAI 兼容客户端"

大多数客户端把 key 放在调用方手里：脚本里写死、agent 每次被告知一遍、流水线配置里散落各处。aibridge 把 key 收拢到本地守护进程（`~/.aibridged/keys.json`），调用方只面对一个稳定的入口：

- **主 agent 调用**：`aibridge chat -m agnes:agnes-2.5-flash "问题"` —— 不需要 key、不需要端口、不需要写脚本
- **程序化调用**：`POST http://127.0.0.1:18923/v1/chat/completions` —— 标准 OpenAI 请求格式，代码里只有一个 URL
- **换 key 只改一处**：keys.json 里改，调用方零改动

## 快速开始

```powershell
cargo build --release

# 1. 配 key（只需一次；daemon 在跑就经 daemon 写，否则写本地 keys.json）
aibridge key set agnes sk-xxxx

# 2. 起 daemon（CLI 会自动发现它：~/.aibridged/port）
aibridge daemon start

# 3. 用
aibridge chat -m agnes:agnes-2.5-flash "你好"
```

### 给 agent 一行交付上下文

```powershell
aibridge ctx           # JSON：daemon 地址、已配 provider（脱敏）、默认模型、调用示例
aibridge ctx --shell   # 可直接 source 的 export AIBRIDGE_* 片段
```

agent 的约定一句话：**需要外部 LLM 时，先 `aibridge ctx` 拿上下文，再 `aibridge chat -m <provider>:<model> "<问题>"`。**

### 程序化调用（LLM 流水线）

daemon 暴露标准 OpenAI 兼容端点，key 由服务端注入：

```bash
curl http://127.0.0.1:18923/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{"model": "agnes-2.5-flash", "messages": [{"role": "user", "content": "你好"}]}'
```

裸模型名会自动用第一个配了 key 的 provider；`provider:*` 会展开为该 provider 的默认模型。

### 多 provider 共存

key 配几家走几家，调用时指定 provider 前缀即可：

```powershell
aibridge key set agnes sk-xxxx
aibridge key set modelscope ms-xxxx

aibridge chat -m agnes:agnes-2.5-flash "你好"          # 走 agnes
aibridge chat -m modelscope:XingChen-AGI/Xing4.0-29B-A4B "你好"   # 走魔搭
aibridge chat -m tongyi:glm-5.4 "你好"                            # 走百炼
aibridge image generate -m tongyi:qwen-image-2.1-pro "一只红苹果" --save apple.png  # 百炼生图
```

注意：魔搭（ModelScope）的文本模型是**特定列表**（如 `XingChen-AGI/Xing4.0-29B-A4B`、`Shanghai_AI_Laboratory/Intern-S2-Preview` 实测可用，其他模型名会报 "no provider supported"）；生图走异步任务，免费额度排队较慢（单次约 5-10 分钟）。百炼生图（qwen-image）走同步端点，秒级到分钟级。

### 图像生成

```powershell
aibridge image generate -m agnes:agnes-image-2.1-flash "一只红色苹果放在白色背景上" --save apple.png
```

同步返回，`--save` 直接下载到本地；不带 `--save` 打印 URL。

### 视频生成

```powershell
aibridge video generate -m agnes:agnes-video-2.5-flash "一只猫向镜头挥手" --save cat.mp4
```

异步：提交 → 轮询（默认 5 秒间隔、10 分钟超时）→ 完成后 `--save` 下载。

### daemon 常驻（开机自启）

```powershell
aibridge daemon install --exe "C:\path\to\aibridge.exe"   # 安装开机自启
aibridge daemon uninstall                                 # 移除
```

装一次，daemon 开机自动起，调用方永远不用手动起。

## 命令一览

| 命令 | 说明 |
|---|---|
| `aibridge chat` | 对话（默认走 daemon，`--direct` 直连，`--json` 输出原始响应） |
| `aibridge stream` | 流式输出 |
| `aibridge ctx` | 给调用方一行交付全部上下文 |
| `aibridge image generate` | 图像生成（文生图/图生图，`--save` 下载） |
| `aibridge video generate` | 视频生成（文生视频，提交→轮询→`--save` 下载） |
| `aibridge transcribe` | 语音转写（文件方式，Deepgram） |
| `aibridge transcribe-url` | 语音转写（URL 方式，paraformer-v2） |
| `aibridge tts` | 语音合成（文本 → 音频，sambert WebSocket） |
| `aibridge daemon start/status/stop` | 守护进程 |
| `aibridge daemon install/uninstall` | 开机自启（daemon 常驻） |
| `aibridge key set/list` | key 管理（脱敏显示） |
| `aibridge providers` | 支持的 30+ provider 清单 |

## 架构

Rust workspace，四个 crate：

| crate | 职责 |
|---|---|
| `aibridge-core` | 核心库：Client、30+ provider（含 anthropic/gemini/cohere/mistral/aws-bedrock/deepgram 原生协议）、图像/视频 provider、tracing、C FFI |
| `aibridge` | CLI |
| `aibridged` | 守护进程：HTTP API、key_store、session、audit、usage、fallback |
| `aibridge-ui` | Tauri + Svelte 桌面端（聊天 / 密钥 / 模型 / 审计 / 用量） |

## 作为库使用

```rust
use aibridge_core::Client;

// 自动发现 daemon（~/.aibridged/port），key 由 daemon 注入
let client = Client::builder().auto_daemon().build();

let resp = client
    .chat_completions_create("agnes:agnes-2.5-flash", vec![ChatMessage::user("你好")], None, None, None, None)
    .await?;
```

也提供 C FFI（`aibridge_client_new` / `aibridge_chat`），其他语言可调用。

## 测试

```powershell
cargo test --workspace
```

## 维护

人类维护者 + AI 贡献者协作维护，CI 是合并门禁。详见 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 许可

MIT，见 [LICENSE](LICENSE)。

> AI生成
