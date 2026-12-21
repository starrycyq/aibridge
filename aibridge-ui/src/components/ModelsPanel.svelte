<script>
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import { t } from "../i18n.js";
  import { fetch } from "@tauri-apps/plugin-http";

  let { apiBase = null, keys = {}, onBack } = $props();

  // 全量 provider 注册表（与 core PROVIDER_ENV_MAP 一致）
  const ALL_PROVIDERS = [
    { id: "agnes", label: "Agnes AI", defaultModel: "agnes-2.5-flash" },
    { id: "modelscope", label: "魔搭 ModelScope", defaultModel: "XingChen-AGI/Xing4.0-29B-A4B" },
    { id: "tongyi", label: "阿里百炼", defaultModel: "glm-5.4" },
    { id: "teleai", label: "天翼 AI", defaultModel: "xing4.1-preview" },
    { id: "volc", label: "火山引擎", defaultModel: "deepseek-v4-1-flash-261214" },
    { id: "zhipu", label: "智谱 GLM", defaultModel: "glm-4.7-flash" },
    { id: "xfyun", label: "讯飞星火", defaultModel: "spark-x2.6-4b" },
    { id: "hunyuan", label: "腾讯混元", defaultModel: "hy4-flash" },
    { id: "openai", label: "OpenAI", defaultModel: "gpt-4o" },
    { id: "deepseek", label: "DeepSeek", defaultModel: "deepseek-chat" },
    { id: "anthropic", label: "Anthropic", defaultModel: "claude-sonnet-4-20250514" },
    { id: "groq", label: "Groq", defaultModel: "llama-3.3-70b-versatile" },
  ];

  let configured = $derived(
    ALL_PROVIDERS.filter((p) => keys[p.id])
  );
  let unconfigured = $derived(
    ALL_PROVIDERS.filter((p) => !keys[p.id])
  );

  onMount(() => {});
</script>

<div class="panel-root">
  <header class="panel-header">
    <button class="back-btn" onclick={onBack} aria-label="Back">
      <Icon name="back" size={18} />
    </button>
    <h1>{$t("models.title")}</h1>
    <span class="header-sub">{$t("models.summary", { configured: configured.length, total: ALL_PROVIDERS.length })}</span>
  </header>

  <div class="panel-content">
    <!-- 已配置 -->
    <section class="section">
      <div class="section-head">
        <span class="section-title">{$t("models.configured", { n: configured.length })}</span>
        <span class="tag ok">{$t("models.configuredTag")}</span>
      </div>
      {#if configured.length === 0}
        <p class="section-empty">{$t("models.noneConfigured")}</p>
      {:else}
        {#each configured as p}
          <div class="provider-row">
            <span class="provider-icon"><Icon name="models" size={16} /></span>
            <div class="provider-info">
              <div class="provider-name">{p.label}</div>
              <div class="provider-id mono">{p.id}:{p.defaultModel}</div>
            </div>
            <span class="provider-status ok">✓</span>
          </div>
        {/each}
      {/if}
    </section>

    <!-- 未配置 -->
    <section class="section">
      <div class="section-head">
        <span class="section-title">{$t("models.unconfigured", { n: unconfigured.length })}</span>
      </div>
      {#if unconfigured.length === 0}
        <p class="section-empty">{$t("models.allConfigured")}</p>
      {:else}
        {#each unconfigured as p}
          <div class="provider-row unconfigured">
            <span class="provider-icon muted"><Icon name="models" size={16} /></span>
            <div class="provider-info">
              <div class="provider-name muted">{p.label}</div>
              <div class="provider-id mono muted">{p.id}:{p.defaultModel}</div>
            </div>
            <span class="provider-status">—</span>
          </div>
        {/each}
      {/if}
    </section>
  </div>
</div>

<style>
  .section {
    margin-bottom: 24px;
  }

  .section-head {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 10px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--border);
  }

  .section-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
  }

  .section-empty {
    font-size: 12px;
    color: var(--text-2);
    padding: 8px 0;
  }

  .provider-row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid transparent;
    transition: border-color 0.15s, background 0.15s;
  }

  .provider-row:hover {
    background: var(--surface);
    border-color: var(--border);
  }

  .provider-row.unconfigured {
    opacity: 0.6;
  }

  .provider-icon {
    color: var(--accent);
    display: flex;
  }

  .provider-icon.muted {
    color: var(--text-2);
  }

  .provider-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .provider-name {
    font-size: 13px;
    color: var(--text);
    font-weight: 500;
  }

  .provider-name.muted {
    color: var(--text-2);
    font-weight: 400;
  }

  .provider-id {
    font-size: 11px;
    color: var(--text-2);
  }

  .provider-status {
    font-size: 14px;
    color: var(--text-2);
  }

  .provider-status.ok {
    color: var(--green);
    font-weight: 600;
  }
</style>
