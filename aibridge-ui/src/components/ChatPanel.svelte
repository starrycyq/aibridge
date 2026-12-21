<script>
  import Icon from "./Icon.svelte";
  import { t } from "../i18n.js";
  import { fetch } from "@tauri-apps/plugin-http";

  let {
    apiBase = null,
    daemonRunning = false,
    systemPrompt = $bindable("You are a helpful assistant."),
    selectedModel = $bindable("openai:gpt-4o"),
    providers = [],
    keys = {},
    onBack,
  } = $props();

  let messages = $state([]);
  let inputText = $state("");
  let streaming = $state(false);
  let scrollRef;

  let configuredProviders = $derived(providers.filter((p) => keys[p.id]));

  function scrollToBottom() {
    if (scrollRef) scrollRef.scrollTop = scrollRef.scrollHeight;
  }

  async function sendMessage() {
    if (!inputText.trim() || streaming || !apiBase) return;
    const userMsg = { role: "user", content: inputText };
    messages = [...messages, userMsg];
    inputText = "";
    streaming = true;
    messages = [...messages, { role: "assistant", content: "" }];
    scrollToBottom();

    try {
      const msgs = [];
      if (systemPrompt.trim()) {
        msgs.push({ role: "system", content: systemPrompt });
      }
      for (const m of messages.slice(0, -1)) {
        msgs.push({ role: m.role, content: m.content });
      }

      const resp = await fetch(`${apiBase}/v1/chat/completions`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ model: selectedModel, messages: msgs, stream: true }),
      });

      if (!resp.ok || !resp.body) {
        const text = await resp.text().catch(() => "request failed");
        throw new Error(text);
      }

      const reader = resp.body.getReader();
      const decoder = new TextDecoder();
      let buffer = "";

      while (true) {
        const { done, value } = await reader.read();
        if (done) break;
        buffer += decoder.decode(value, { stream: true });
        const lines = buffer.split("\n");
        buffer = lines.pop() || "";

        for (const line of lines) {
          if (!line.startsWith("data: ")) continue;
          const data = line.slice(6).trim();
          if (data === "[DONE]") continue;
          try {
            const chunk = JSON.parse(data);
            if (chunk.error) {
              const last = messages.length - 1;
              messages[last] = {
                ...messages[last],
                content: messages[last].content + `Error: ${chunk.error}`,
              };
              messages = [...messages];
              continue;
            }
            for (const choice of chunk.choices || []) {
              if (choice.delta?.content) {
                const last = messages.length - 1;
                messages[last] = {
                  ...messages[last],
                  content: messages[last].content + choice.delta.content,
                };
                messages = [...messages];
                scrollToBottom();
              }
            }
          } catch {
            // ignore malformed keep-alive lines
          }
        }
      }
    } catch (e) {
      const last = messages.length - 1;
      const existing = messages[last]?.content || "";
      messages[last] = { ...messages[last], content: existing + `Error: ${e}` };
      messages = [...messages];
    }
    streaming = false;
    scrollToBottom();
  }

  function clearChat() {
    if (streaming) return;
    messages = [];
  }

  function handleKeydown(e) {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      sendMessage();
    }
  }
</script>

<div class="panel-root">
  <header class="panel-header">
    <button class="back-btn" onclick={onBack} aria-label="Back">
      <Icon name="back" size={18} />
    </button>
    <h1>{$t("chat.title")}</h1>
    <select value={selectedModel} onchange={(e) => (selectedModel = e.currentTarget.value)} disabled={!daemonRunning}>
      {#if configuredProviders.length > 0}
        {#each configuredProviders as p}
          <option value="{p.id}:*">{p.id}:*</option>
        {/each}
      {/if}
      <option value="openai:gpt-4o">openai:gpt-4o</option>
      <option value="deepseek:deepseek-chat">deepseek:deepseek-chat</option>
      <option value="zhipu:glm-4.7-flash">zhipu:glm-4.7-flash</option>
      <option value="agnes:agnes-2.5-flash">agnes:agnes-2.5-flash</option>
      <option value="modelscope:XingChen-AGI/Xing4.0-29B-A4B">modelscope:XingChen-AGI/Xing4.0-29B-A4B</option>
      <option value="tongyi:glm-5.4">tongyi:glm-5.4</option>
      <option value="teleai:xing4.1-preview">teleai:xing4.1-preview</option>
      <option value="volc:deepseek-v4-1-flash-261214">volc:deepseek-v4-1-flash-261214</option>
      <option value="xfyun:spark-x2.6-4b">xfyun:spark-x2.6-4b</option>
      <option value="hunyuan:hy4-flash">hunyuan:hy4-flash</option>
    </select>
    <button class="btn ghost sm" onclick={clearChat} disabled={streaming || messages.length === 0}>{$t("chat.clear")}</button>
  </header>

  <div class="messages" bind:this={scrollRef}>
    {#if messages.length === 0}
      <div class="empty">
        <div class="empty-icon"><Icon name="chat" size={44} /></div>
        <p>{$t("chat.empty.title")}</p>
        <p class="hint">
          {Object.keys(keys).length > 0
            ? $t("chat.empty.withKey") + selectedModel + $t("chat.empty.noKeySuffix")
            : $t("chat.empty.noKey")}
        </p>
      </div>
    {:else}
      {#each messages as msg}
        <div class="msg" class:user={msg.role === "user"} class:assistant={msg.role === "assistant"}>
          <div class="msg-role">{msg.role === "user" ? $t("chat.role.user") : $t("chat.role.ai")}</div>
          <div class="msg-content">{msg.content}</div>
        </div>
      {/each}
    {/if}
  </div>

  <div class="input-bar">
    <input
      type="text"
      bind:value={inputText}
      placeholder={streaming ? $t("chat.input.waiting") : $t("chat.input.placeholder")}
      disabled={!daemonRunning || streaming}
      onkeydown={handleKeydown}
    />
    <button class="send-btn" onclick={sendMessage} disabled={!daemonRunning || streaming || !inputText.trim()} aria-label="Send">
      {#if streaming}
        <span class="dots">···</span>
      {:else}
        <Icon name="send" size={18} />
      {/if}
    </button>
  </div>
</div>

<style>
  .messages {
    flex: 1;
    overflow-y: auto;
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .empty-icon {
    color: var(--accent);
    opacity: 0.7;
    margin-bottom: 4px;
  }

  .msg {
    max-width: 78%;
    padding: 11px 15px;
    border-radius: var(--radius);
    line-height: 1.55;
    font-size: 13.5px;
  }

  .msg.user {
    align-self: flex-end;
    background: var(--accent);
    color: #fff;
  }

  .msg.assistant {
    align-self: flex-start;
    background: var(--surface);
    border: 1px solid var(--border);
  }

  .msg-role {
    font-size: 10px;
    font-weight: 600;
    margin-bottom: 4px;
    opacity: 0.65;
    letter-spacing: 0.4px;
    text-transform: uppercase;
  }

  .msg-content {
    white-space: pre-wrap;
    word-break: break-word;
  }

  .input-bar {
    display: flex;
    gap: 8px;
    padding: 14px 20px;
    border-top: 1px solid var(--border);
    background: var(--surface);
    flex-shrink: 0;
  }

  .input-bar input {
    flex: 1;
    height: 38px;
  }

  .send-btn {
    width: 38px;
    height: 38px;
    padding: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--accent);
    color: #fff;
    border-radius: var(--radius-sm);
  }

  .send-btn:hover:not(:disabled) {
    background: var(--accent-hover);
  }

  .dots {
    font-size: 16px;
    letter-spacing: 1px;
    line-height: 1;
  }
</style>
