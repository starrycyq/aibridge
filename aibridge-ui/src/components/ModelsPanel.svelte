<script>
  import Icon from "./Icon.svelte";
  import { t } from "../i18n.js";

  let { keys = {}, providers = [], onBack } = $props();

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

  // 合并自定义 provider（/providers 返回的 custom=true 的）
  let customProviders = $derived(
    providers.filter((p) => p.custom).map((p) => ({
      id: p.id,
      label: p.id,
      defaultModel: "",
    }))
  );
  let allProviders = $derived([...ALL_PROVIDERS, ...customProviders]);

  let configured = $derived(
    allProviders.filter((p) => keys[p.id])
  );
  let unconfigured = $derived(
    allProviders.filter((p) => !keys[p.id])
  );
</script>

<div class="panel-root">
  <header class="panel-header">
    <button class="back-btn" onclick={onBack} aria-label="Back">
      <Icon name="back" size={18} />
    </button>
    <h1>{$t("models.title")}</h1>
    <span class="header-sub">{$t("models.summary", { configured: configured.length, total: allProviders.length })}</span>
  </header>

  <div class="panel-content">
    <div class="columns">
      <!-- 已配置 -->
      <section class="column">
        <div class="column-head">
          <span class="column-title">{$t("models.configured", { n: configured.length })}</span>
          <span class="tag ok">{$t("models.configuredTag")}</span>
        </div>
        {#if configured.length === 0}
          <p class="column-empty">{$t("models.noneConfigured")}</p>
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
      <section class="column">
        <div class="column-head">
          <span class="column-title">{$t("models.unconfigured", { n: unconfigured.length })}</span>
        </div>
        {#if unconfigured.length === 0}
          <p class="column-empty">{$t("models.allConfigured")}</p>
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
</div>

<style>
  .columns {
    display: flex;
    gap: 20px;
    height: 100%;
  }

  .column {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .column-head {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 10px;
    padding-bottom: 8px;
    border-bottom: 2px solid var(--border);
  }

  .column-title {
    font-size: 14px;
    font-weight: 600;
    color: var(--text);
  }

  .column-empty {
    font-size: 12px;
    color: var(--text-2);
    padding: 12px 0;
  }

  .provider-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid transparent;
    transition: border-color 0.15s, background 0.15s;
    margin-bottom: 2px;
  }

  .provider-row:hover {
    background: var(--surface);
    border-color: var(--border);
  }

  .provider-row.unconfigured {
    opacity: 0.55;
  }

  .provider-icon {
    color: var(--accent);
    display: flex;
    flex-shrink: 0;
  }

  .provider-icon.muted {
    color: var(--text-2);
  }

  .provider-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .provider-name {
    font-size: 12px;
    color: var(--text);
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .provider-name.muted {
    color: var(--text-2);
    font-weight: 400;
  }

  .provider-id {
    font-size: 10px;
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .provider-status {
    font-size: 13px;
    color: var(--text-2);
    flex-shrink: 0;
  }

  .provider-status.ok {
    color: var(--green);
    font-weight: 600;
  }
</style>
