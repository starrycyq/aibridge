<script>
  import Icon from "./Icon.svelte";
  import { t } from "../i18n.js";

  let { api = null, providers = [], keys = {}, onRefresh, onBack } = $props();

  // 全量 provider 注册表（与 core PROVIDER_ENV_MAP 一致）
  const ALL_PROVIDERS = [
    { id: "agnes", label: "Agnes AI" },
    { id: "modelscope", label: "魔搭 ModelScope" },
    { id: "tongyi", label: "阿里百炼" },
    { id: "teleai", label: "天翼 AI" },
    { id: "volc", label: "火山引擎" },
    { id: "zhipu", label: "智谱 GLM" },
    { id: "xfyun", label: "讯飞星火" },
    { id: "hunyuan", label: "腾讯混元" },
    { id: "openai", label: "OpenAI" },
    { id: "deepseek", label: "DeepSeek" },
    { id: "anthropic", label: "Anthropic" },
    { id: "groq", label: "Groq" },
  ];

  // 合并自定义 provider（/providers 返回的 custom=true 的）
  let customProviders = $derived(
    providers.filter((p) => p.custom).map((p) => ({ id: p.id, label: p.id }))
  );
  let allProviders = $derived([...ALL_PROVIDERS, ...customProviders]);

  function providerInfo(id) {
    const p = allProviders.find((x) => x.id === id);
    return p || { id, label: id };
  }

  let configured = $derived(
    allProviders.filter((p) => keys[p.id] && keys[p.id].key)
  );
  let unconfigured = $derived(
    allProviders.filter((p) => !(keys[p.id] && keys[p.id].key))
  );

  // 卡片展开状态：open[id] === false 表示已配置卡片被折叠；未配置默认折叠
  let open = $state({});
  function isOpen(id) {
    const isConfigured = keys[id] && keys[id].key;
    if (isConfigured) return open[id] !== false; // 默认展开
    return open[id] === true; // 默认折叠
  }
  function toggleOpen(id) {
    const isConfigured = keys[id] && keys[id].key;
    if (isConfigured) {
      open[id] = open[id] === false ? true : false;
    } else {
      open[id] = true;
    }
  }

  // 内联 key 编辑状态（per-provider）
  let keyInputs = $state({});
  $effect.pre(() => {
    // 依赖 keys/allProviders，仅补齐缺失项，不覆盖用户编辑
    const _k = keys;
    for (const p of allProviders) {
      if (!keyInputs[p.id]) {
        const e = keys[p.id];
        keyInputs[p.id] = { key: e?.key || "", baseUrl: e?.base_url || "" };
      }
    }
  });
  function editOf(id) {
    return keyInputs[id] || { key: "", baseUrl: "" };
  }

  // 添加模型表单状态
  let addingModel = $state(null); // provider id
  let newModelName = $state("");
  let newModelUrl = $state("");
  let newModelKind = $state("chat");
  const KIND_OPTIONS = ["chat", "embedding", "image", "audio", "rerank"];

  let toast = $state("");
  let busy = $state(false);

  function maskKey(key) {
    if (!key) return "";
    if (key.length <= 8) return "****";
    return key.slice(0, 4) + "****" + key.slice(-4);
  }

  function flash(msg) {
    toast = msg;
    setTimeout(() => (toast = ""), 2500);
  }

  async function saveKey(id) {
    if (!api) return;
    const edit = editOf(id);
    if (!edit.key.trim()) {
      flash($t("provider.emptyKey"));
      return;
    }
    busy = true;
    try {
      await api("/keys", {
        method: "POST",
        body: {
          provider: id,
          key: edit.key.trim(),
          base_url: edit.baseUrl.trim() || null,
        },
      });
      await onRefresh();
      flash($t("keys.saved", { p: id }));
    } catch (e) {
      flash(`Error: ${e}`);
    }
    busy = false;
  }

  async function deleteProvider(id) {
    if (!api) return;
    if (!window.confirm($t("provider.deleteConfirm", { p: id }))) return;
    busy = true;
    try {
      await api(`/keys/${id}`, { method: "DELETE" });
      await onRefresh();
      if (open[id] !== undefined) open[id] = false;
      flash($t("provider.deleted", { p: id }));
    } catch (e) {
      flash(`Error: ${e}`);
    }
    busy = false;
  }

  function startAddModel(id) {
    addingModel = id;
    newModelName = "";
    newModelUrl = "";
    newModelKind = "chat";
  }

  async function addModel() {
    if (!addingModel || !api) return;
    if (!newModelName.trim()) {
      flash($t("provider.emptyModelName"));
      return;
    }
    busy = true;
    try {
      await api(`/keys/${addingModel}/models`, {
        method: "POST",
        body: {
          name: newModelName.trim(),
          url: newModelUrl.trim(),
          kind: newModelKind,
        },
      });
      await onRefresh();
      flash($t("provider.modelAdded"));
      addingModel = null;
    } catch (e) {
      flash(`Error: ${e}`);
    }
    busy = false;
  }

  async function deleteModel(providerId, modelName) {
    if (!api) return;
    busy = true;
    try {
      await api(`/keys/${providerId}/models/${encodeURIComponent(modelName)}`, {
        method: "DELETE",
      });
      await onRefresh();
      flash($t("provider.modelDeleted"));
    } catch (e) {
      flash(`Error: ${e}`);
    }
    busy = false;
  }
</script>

<div class="panel-root">
  <header class="panel-header">
    <button class="back-btn" onclick={onBack} aria-label="Back">
      <Icon name="back" size={18} />
    </button>
    <h1>{$t("provider.title")}</h1>
    <span class="header-sub">
      {$t("provider.configured", { n: configured.length, total: allProviders.length })}
    </span>
  </header>

  <div class="panel-content">
    {#if toast}
      <div class="toast">{toast}</div>
    {/if}

    {#if allProviders.length === 0}
      <div class="empty">
        <p>{$t("provider.noProviders")}</p>
        <p class="hint">{$t("provider.daemonHint")}</p>
      </div>
    {:else}
      <div class="provider-list">
        {#each allProviders as p (p.id)}
          {@const info = providerInfo(p.id)}
          {@const cfg = keys[p.id]}
          {@const isConfigured = cfg && cfg.key}
          {@const models = cfg?.models || []}
          <div class="card" class:configured={isConfigured} class:unconfigured={!isConfigured}>
            <!-- 卡片头部 -->
            <div class="card-head" onclick={() => toggleOpen(p.id)}>
              <span class="chevron" class:open={isOpen(p.id)} aria-hidden="true"></span>
              <span class="head-id mono">{p.id}</span>
              {#if info.label}
                <span class="head-label">{info.label}</span>
              {/if}
              {#if isConfigured}
                <span class="key-mask mono" title={cfg.key}>{maskKey(cfg.key)}</span>
              {:else}
                <span class="head-tag">{$t("keys.unset")}</span>
              {/if}
              <div class="head-actions">
                {#if isConfigured}
                  <button
                    class="btn sm danger"
                    onclick={(e) => { e.stopPropagation(); deleteProvider(p.id); }}
                    disabled={busy}
                    aria-label={$t("provider.delete")}
                  >
                    <Icon name="trash" size={13} />
                  </button>
                {/if}
                <button class="btn sm" onclick={(e) => { e.stopPropagation(); toggleOpen(p.id); }}>
                  {isOpen(p.id) ? $t("provider.collapse") : isConfigured ? $t("provider.expand") : $t("provider.setKey")}
                </button>
              </div>
            </div>

            <!-- 卡片主体（展开时显示） -->
            {#if isOpen(p.id)}
              <div class="card-body">
                <div class="field-row">
                  <label class="field">
                    <span class="field-label">{$t("provider.apiKey")}</span>
                    <input type="password" bind:value={keyInputs[p.id].key} placeholder="sk-..." />
                  </label>
                  <label class="field">
                    <span class="field-label">{$t("provider.baseUrl")}</span>
                    <input type="text" bind:value={keyInputs[p.id].baseUrl} placeholder="https://api.example.com/v1" />
                  </label>
                </div>
                <div class="body-actions">
                  <button class="btn primary sm" onclick={() => saveKey(p.id)} disabled={busy}>
                    {busy ? $t("provider.saving") : $t("provider.save")}
                  </button>
                </div>

                {#if isConfigured}
                  <div class="models-section">
                    <div class="models-head">
                      <span class="models-title">{$t("provider.models")}</span>
                      <button class="btn sm" onclick={() => startAddModel(p.id)}>
                        <Icon name="plus" size={13} /> {$t("provider.addModel")}
                      </button>
                    </div>

                    {#if addingModel === p.id}
                      <div class="add-model-form">
                        <input type="text" bind:value={newModelName} placeholder={$t("provider.modelName")} />
                        <input type="text" bind:value={newModelUrl} placeholder={$t("provider.modelUrl")} />
                        <select bind:value={newModelKind}>
                          {#each KIND_OPTIONS as k}
                            <option value={k}>{k}</option>
                          {/each}
                        </select>
                        <button class="btn primary sm" onclick={addModel} disabled={busy}>
                          {$t("provider.save")}
                        </button>
                        <button class="btn ghost sm" onclick={() => (addingModel = null)}>
                          {$t("provider.cancel")}
                        </button>
                      </div>
                    {/if}

                    {#if models.length === 0 && addingModel !== p.id}
                      <p class="models-empty">{$t("provider.noModels")}</p>
                    {:else}
                      {#each models as m (m.name)}
                        <div class="model-row">
                          <span class="model-name mono">{m.name}</span>
                          <span class="model-url mono" title={m.url}>{m.url || "—"}</span>
                          <span class="tag">{m.kind || "chat"}</span>
                          <button
                            class="btn sm danger"
                            onclick={() => deleteModel(p.id, m.name)}
                            disabled={busy}
                            aria-label={$t("provider.delete")}
                          >
                            <Icon name="trash" size={13} />
                          </button>
                        </div>
                      {/each}
                    {/if}
                  </div>
                {/if}
              </div>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .toast {
    background: rgba(99, 102, 241, 0.12);
    border: 1px solid rgba(99, 102, 241, 0.3);
    color: var(--accent);
    padding: 8px 14px;
    border-radius: var(--radius-sm);
    font-size: 12px;
    margin-bottom: 16px;
  }

  .provider-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
    max-width: 760px;
  }

  .card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    overflow: hidden;
    transition: border-color 0.15s, box-shadow 0.15s;
  }

  .card:hover {
    border-color: var(--border);
  }

  .card.configured {
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.04);
  }

  .card.unconfigured {
    opacity: 0.6;
    background: var(--surface-2);
  }

  .card-head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
    cursor: pointer;
    user-select: none;
  }

  .card-head:hover {
    background: var(--surface-2);
  }

  .chevron {
    width: 0;
    height: 0;
    border-left: 4px solid var(--text-2);
    border-top: 4px solid transparent;
    border-bottom: 4px solid transparent;
    transition: transform 0.15s;
    flex-shrink: 0;
  }

  .chevron.open {
    transform: rotate(90deg);
  }

  .head-id {
    font-size: 12px;
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
  }

  .head-label {
    font-size: 13px;
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .head-tag {
    font-size: 10px;
    color: var(--text-2);
    padding: 2px 8px;
    border-radius: 10px;
    background: var(--surface-2);
    border: 1px solid var(--border);
  }

  .key-mask {
    font-size: 12px;
    color: var(--green);
    background: rgba(34, 197, 94, 0.1);
    padding: 2px 8px;
    border-radius: var(--radius-sm);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 220px;
  }

  .head-actions {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .card-body {
    padding: 0 12px 12px;
    border-top: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .field-row {
    display: flex;
    gap: 10px;
  }

  .field {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .field-label {
    font-size: 12px;
    color: var(--text-2);
  }

  .field input {
    width: 100%;
  }

  .body-actions {
    display: flex;
    justify-content: flex-end;
  }

  .models-section {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .models-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: 2px;
  }

  .models-title {
    font-size: 14px;
    font-weight: 600;
    color: var(--text);
  }

  .add-model-form {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    padding: 8px;
    background: var(--surface-2);
    border: 1px dashed var(--border);
    border-radius: var(--radius-sm);
  }

  .add-model-form input,
  .add-model-form select {
    flex: 1;
    min-width: 120px;
  }

  .models-empty {
    font-size: 12px;
    color: var(--text-2);
    padding: 6px 0;
  }

  .model-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    border: 1px solid transparent;
    transition: background 0.15s, border-color 0.15s;
  }

  .model-row:hover {
    background: var(--surface-2);
    border-color: var(--border);
  }

  .model-name {
    font-size: 12px;
    font-weight: 500;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
    flex: 0 1 auto;
  }

  .model-url {
    font-size: 12px;
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    flex: 1;
    min-width: 0;
  }

  .model-row .tag {
    flex-shrink: 0;
  }

  .model-row .btn.danger {
    flex-shrink: 0;
  }
</style>
