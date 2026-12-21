<script>
  import { onMount } from "svelte";
  
  import Icon from "./Icon.svelte";
  import { t } from "../i18n.js";

  let {
    api = null,
    systemPrompt = $bindable("You are a helpful assistant."),
    selectedModel = $bindable("openai:gpt-4o"),
    providers = [],
    keys = {},
    onBack,
  } = $props();

  let fallbackChains = $state({});
  let loadingFallback = $state(true);
  let editingProvider = $state("");
  let editingChain = $state("");
  let editing = $state(false);
  let toast = $state("");

  let configuredProviders = $derived(providers.filter((p) => keys[p.id]));

  async function loadFallback() {
    if (!api) {
      loadingFallback = false;
      return;
    }
    loadingFallback = true;
    try {
      const resp = await api(`/fallback`);
      const data = await resp.json();
      fallbackChains = data.chains || {};
    } catch (e) {
      console.error(e);
    }
    loadingFallback = false;
  }

  function startAdd() {
    editing = true;
    editingProvider = "";
    editingChain = "";
  }

  function startEdit(provider) {
    editing = true;
    editingProvider = provider;
    editingChain = (fallbackChains[provider] || []).join(", ");
  }

  function cancelEdit() {
    editing = false;
    editingProvider = "";
    editingChain = "";
  }

  async function saveFallback() {
    const provider = editingProvider.trim();
    if (!provider || !api) return;
    const chain = editingChain
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    try {
      await api(`/fallback`, {
        method: "POST",
        body: { provider, chain },
      });
      await loadFallback();
      toast = $t("settings.fallbackSaved", { p: provider });
      cancelEdit();
      setTimeout(() => (toast = ""), 2500);
    } catch (e) {
      toast = `Error: ${e}`;
    }
  }

  async function deleteFallback(provider) {
    if (!api) return;
    if (!confirm($t("settings.fallbackDeleteConfirm", { p: provider }))) return;
    try {
      await api(`/fallback/${encodeURIComponent(provider)}`, {
        method: "DELETE",
      });
      await loadFallback();
      toast = $t("settings.fallbackDeleted", { p: provider });
      setTimeout(() => (toast = ""), 2500);
    } catch (e) {
      toast = `Error: ${e}`;
    }
  }

  onMount(loadFallback);

  // 自定义 provider
  let customId = $state("");
  let customLabel = $state("");
  let customUrl = $state("");
  let customKey = $state("");
  let customModel = $state("");

  async function saveCustomProvider() {
    if (!customId.trim() || !customUrl.trim() || !customKey.trim()) return;
    try {
      await api("/keys", {
        method: "POST",
        body: {
          provider: customId.trim(),
          key: customKey.trim(),
          base_url: customUrl.trim(),
        },
      });
      toast = `已添加: ${customLabel || customId}`;
      customId = "";
      customLabel = "";
      customUrl = "";
      customKey = "";
      customModel = "";
      setTimeout(() => (toast = ""), 3000);
    } catch (e) {
      toast = `Error: ${e}`;
    }
  }
</script>

<div class="panel-root">
  <header class="panel-header">
    <button class="back-btn" onclick={onBack} aria-label="Back">
      <Icon name="back" size={18} />
    </button>
    <h1>{$t("settings.title")}</h1>
  </header>

  <div class="panel-content">
    {#if toast}
      <div class="toast">{toast}</div>
    {/if}

    <section class="section">
      <h2>{$t("settings.systemPrompt")}</h2>
      <p class="hint">{$t("settings.systemPromptHint")}</p>
      <textarea bind:value={systemPrompt} rows="4" placeholder="You are a helpful assistant..."></textarea>
    </section>

    <section class="section">
      <h2>{$t("settings.defaultModel")}</h2>
      <p class="hint">{$t("settings.defaultModelHint")}</p>
      <select bind:value={selectedModel}>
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
    </section>

    <section class="section">
      <div class="section-head">
        <div>
          <h2>{$t("settings.fallback")}</h2>
          <p class="hint">{$t("settings.fallbackHint")}</p>
        </div>
        {#if !editing}
          <button class="btn sm" onclick={startAdd}>
            <Icon name="plus" size={13} /> {$t("settings.add")}
          </button>
        {/if}
      </div>

      {#if loadingFallback}
        <p class="muted">Loading...</p>
      {:else if Object.keys(fallbackChains).length === 0 && !editing}
        <div class="empty-inline">
          <p>{$t("settings.fallbackEmpty")}</p>
        </div>
      {:else}
        <div class="fallback-list">
          {#each Object.entries(fallbackChains) as [provider, chain]}
            <div class="fallback-row">
              <div class="fallback-provider mono">{provider}</div>
              <div class="fallback-chain">
                {#if chain.length === 0}
                  <span class="muted">{$t("settings.fallbackChainEmpty")}</span>
                {:else}
                  {#each chain as c, i}
                    {#if i > 0}
                      <span class="arrow">→</span>
                    {/if}
                    <span class="chip mono">{c}</span>
                  {/each}
                {/if}
              </div>
              <div class="fallback-actions">
                <button class="btn ghost sm" onclick={() => startEdit(provider)}>{$t("settings.edit")}</button>
                <button class="btn danger sm" onclick={() => deleteFallback(provider)}>{$t("settings.delete")}</button>
              </div>
            </div>
          {/each}
        </div>
      {/if}

      {#if editing}
        <div class="fallback-edit">
          <div class="edit-row">
            <label>{$t("settings.provider")}
              <input type="text" bind:value={editingProvider} placeholder="openai" disabled={!!fallbackChains[editingProvider]} />
            </label>
          </div>
          <div class="edit-row">
            <label>{$t("settings.chainLabel")}
              <input type="text" bind:value={editingChain} placeholder="deepseek, qwen, zhipu" />
            </label>
          </div>
          <div class="edit-actions">
            <button class="btn ghost" onclick={cancelEdit}>{$t("settings.cancel")}</button>
            <button class="btn primary" onclick={saveFallback} disabled={!editingProvider.trim()}>
              {$t("settings.save")}
            </button>
          </div>
        </div>
      {/if}
    </section>

    <!-- 自定义提供商 -->
    <section class="section">
      <div class="section-head">
        <div>
          <h2>自定义提供商</h2>
          <p class="hint">添加任意 OpenAI 兼容接口的 provider（名称 + Base URL + Key + 模型名）</p>
        </div>
      </div>
      <div class="custom-form">
        <div class="edit-row">
          <label>提供商 ID
            <input type="text" bind:value={customId} placeholder="my-provider" />
          </label>
        </div>
        <div class="edit-row">
          <label>显示名称
            <input type="text" bind:value={customLabel} placeholder="我的提供商" />
          </label>
        </div>
        <div class="edit-row">
          <label>Base URL
            <input type="text" bind:value={customUrl} placeholder="https://api.example.com/v1" />
          </label>
        </div>
        <div class="edit-row">
          <label>API Key
            <input type="password" bind:value={customKey} placeholder="sk-..." />
          </label>
        </div>
        <div class="edit-row">
          <label>默认模型
            <input type="text" bind:value={customModel} placeholder="model-name" />
          </label>
        </div>
        <div class="edit-actions">
          <button class="btn primary" onclick={saveCustomProvider} disabled={!customId.trim() || !customUrl.trim() || !customKey.trim()}>
            添加提供商
          </button>
        </div>
      </div>
    </section>
  </div>
</div>

<style>
  .toast {
    background: rgba(99, 102, 241, 0.12);
    border: 1px solid rgba(99, 102, 241, 0.3);
    color: #a5b4fc;
    padding: 8px 14px;
    border-radius: var(--radius-sm);
    font-size: 12px;
    margin-bottom: 16px;
  }

  .section {
    margin-bottom: 28px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .section h2 {
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
  }

  .section-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
  }

  .section textarea,
  .section select {
    width: 100%;
    margin-top: 4px;
  }

  .empty-inline {
    padding: 16px;
    text-align: center;
    color: var(--text-2);
    font-size: 12px;
    border: 1px dashed var(--border);
    border-radius: var(--radius-sm);
  }

  .fallback-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 8px;
  }

  .fallback-row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 14px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
  }

  .fallback-provider {
    font-weight: 600;
    color: var(--text);
    min-width: 90px;
    font-size: 12px;
  }

  .fallback-chain {
    flex: 1;
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
  }

  .chip {
    background: rgba(99, 102, 241, 0.12);
    border: 1px solid rgba(99, 102, 241, 0.25);
    color: #a5b4fc;
    padding: 2px 8px;
    border-radius: 10px;
    font-size: 11px;
  }

  .arrow {
    color: var(--text-2);
    font-size: 11px;
  }

  .fallback-actions {
    display: flex;
    gap: 6px;
  }

  .fallback-edit {
    margin-top: 12px;
    padding: 16px;
    background: var(--surface);
    border: 1px solid var(--accent);
    border-radius: var(--radius);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .edit-row {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .edit-row label {
    font-size: 11px;
    color: var(--text-2);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .edit-row input {
    width: 100%;
  }

  .edit-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 4px;
  }
</style>
