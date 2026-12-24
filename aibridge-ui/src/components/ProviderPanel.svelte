<script>
  import Icon from "./Icon.svelte";
  import { t } from "../i18n.js";

  let { api = null, providers = [], keys = {}, onRefresh, onBack } = $props();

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

  let customProviders = $derived(
    providers.filter((p) => p.custom).map((p) => ({ id: p.id, label: p.id }))
  );
  let allProviders = $derived([...ALL_PROVIDERS, ...customProviders]);

  let configured = $derived(
    allProviders.filter((p) => keys[p.id] && keys[p.id].key)
  );
  let unconfigured = $derived(
    allProviders.filter((p) => !(keys[p.id] && keys[p.id].key))
  );

  let open = $state({});
  function isOpen(id) {
    const isConfigured = keys[id] && keys[id].key;
    if (isConfigured) return open[id] !== false;
    return open[id] === true;
  }
  function toggleOpen(id) {
    const isConfigured = keys[id] && keys[id].key;
    if (isConfigured) {
      open[id] = open[id] === false ? true : false;
    } else {
      open[id] = true;
    }
  }

  let keyInputs = $state({});
  $effect.pre(() => {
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

  let addingModel = $state(null);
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
    if (!edit.key.trim()) { flash("请输入 API Key"); return; }
    busy = true;
    try {
      await api("/keys", {
        method: "POST",
        body: { provider: id, key: edit.key.trim(), base_url: edit.baseUrl.trim() || null },
      });
      await onRefresh();
      flash(`${id} 已保存`);
    } catch (e) { flash(`Error: ${e}`); }
    busy = false;
  }

  async function deleteProvider(id) {
    if (!api) return;
    if (!window.confirm(`删除 ${id}？`)) return;
    busy = true;
    try {
      await api(`/keys/${id}`, { method: "DELETE" });
      await onRefresh();
      flash(`${id} 已删除`);
    } catch (e) { flash(`Error: ${e}`); }
    busy = false;
  }

  function startAddModel(id) { addingModel = id; newModelName = ""; newModelUrl = ""; newModelKind = "chat"; }
  async function addModel() {
    if (!addingModel || !api) return;
    if (!newModelName.trim()) { flash("请输入模型名"); return; }
    busy = true;
    try {
      await api(`/keys/${addingModel}/models`, {
        method: "POST",
        body: { name: newModelName.trim(), url: newModelUrl.trim(), kind: newModelKind },
      });
      await onRefresh();
      flash("模型已添加");
      addingModel = null;
    } catch (e) { flash(`Error: ${e}`); }
    busy = false;
  }
  async function deleteModel(providerId, modelName) {
    if (!api) return;
    busy = true;
    try {
      await api(`/keys/${providerId}/models/${encodeURIComponent(modelName)}`, { method: "DELETE" });
      await onRefresh();
      flash("模型已删除");
    } catch (e) { flash(`Error: ${e}`); }
    busy = false;
  }
</script>

<div class="panel-root">
  <header class="panel-header">
    <button class="back-btn" onclick={onBack} aria-label="Back">
      <Icon name="back" size={18} />
    </button>
    <h1>提供商</h1>
    <span class="header-sub">已配置 {configured.length} / {allProviders.length}</span>
  </header>

  <div class="panel-content">
    {#if toast}<div class="toast">{toast}</div>{/if}

    {#if allProviders.length === 0}
      <div class="empty"><p>未加载到提供商</p><p class="hint">请确保 daemon 正在运行</p></div>
    {:else}
      <div class="provider-list">
        {#each allProviders as p (p.id)}
          {@const info = allProviders.find((x) => x.id === p.id)}
          {@const cfg = keys[p.id]}
          {@const isConfigured = cfg && cfg.key}
          {@const models = cfg?.models || []}
          <div class="card" class:configured={isConfigured}>
            <div class="card-head" onclick={() => toggleOpen(p.id)}>
              <span class="chevron" class:open={isOpen(p.id)}></span>
              <span class="head-id">{p.id}</span>
              {#if info?.label}<span class="head-label">{info.label}</span>{/if}
              {#if isConfigured}
                <span class="key-mask">{maskKey(cfg.key)}</span>
              {:else}
                <span class="head-tag">未设置</span>
              {/if}
              <div class="head-actions">
                {#if isConfigured}
                  <button class="btn-icon danger" onclick={(e) => { e.stopPropagation(); deleteProvider(p.id); }} disabled={busy} aria-label="删除">
                    <Icon name="trash" size={14} />
                  </button>
                {/if}
                <button class="btn-icon" onclick={(e) => { e.stopPropagation(); toggleOpen(p.id); }}>
                  {isOpen(p.id) ? "收起" : "展开"}
                </button>
              </div>
            </div>

            {#if isOpen(p.id)}
              <div class="card-body">
                <div class="field-row">
                  <label class="field">
                    <span class="field-label">API Key</span>
                    <input type="password" bind:value={keyInputs[p.id].key} placeholder="sk-..." />
                  </label>
                  <label class="field">
                    <span class="field-label">Base URL</span>
                    <input type="text" bind:value={keyInputs[p.id].baseUrl} placeholder="https://api.example.com/v1" />
                  </label>
                </div>
                <div class="body-actions">
                  <button class="btn primary" onclick={() => saveKey(p.id)} disabled={busy}>
                    {busy ? "保存中..." : "保存"}
                  </button>
                </div>

                {#if isConfigured}
                  <div class="models-section">
                    <div class="models-head">
                      <span class="models-title">模型列表</span>
                      <button class="btn sm" onclick={() => startAddModel(p.id)}>
                        <Icon name="plus" size={13} /> 添加模型
                      </button>
                    </div>

                    {#if addingModel === p.id}
                      <div class="add-model-form">
                        <input type="text" bind:value={newModelName} placeholder="模型名称" />
                        <input type="text" bind:value={newModelUrl} placeholder="接口地址（可选）" />
                        <select bind:value={newModelKind}>
                          {#each KIND_OPTIONS as k}<option value={k}>{k}</option>{/each}
                        </select>
                        <button class="btn primary sm" onclick={addModel} disabled={busy}>保存</button>
                        <button class="btn ghost sm" onclick={() => (addingModel = null)}>取消</button>
                      </div>
                    {/if}

                    {#if models.length === 0 && addingModel !== p.id}
                      <p class="models-empty">暂无模型，点击「添加模型」</p>
                    {:else}
                      {#each models as m (m.name)}
                        <div class="model-row">
                          <span class="model-name">{m.name}</span>
                          <span class="model-url" title={m.url}>{m.url || "—"}</span>
                          <span class="tag">{m.kind || "chat"}</span>
                          <button class="btn-icon danger" onclick={() => deleteModel(p.id, m.name)} disabled={busy} aria-label="删除">
                            <Icon name="trash" size={14} />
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
    background: rgba(99, 102, 241, 0.1);
    border: 1px solid rgba(99, 102, 241, 0.25);
    color: var(--accent);
    padding: 8px 14px;
    border-radius: 8px;
    font-size: 13px;
    margin-bottom: 16px;
  }

  .provider-list {
    display: flex;
    flex-direction: column;
    gap: 12px;
    max-width: 800px;
  }

  .card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    overflow: hidden;
    transition: border-color 0.15s, box-shadow 0.15s;
  }

  .card.configured {
    border-color: rgba(34, 197, 94, 0.2);
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.04);
  }

  .card:not(.configured) {
    background: var(--surface-2);
  }

  .card-head {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 16px;
    cursor: pointer;
    user-select: none;
  }

  .card-head:hover {
    background: var(--surface-2);
  }

  .chevron {
    width: 0;
    height: 0;
    border-left: 5px solid var(--text-2);
    border-top: 4px solid transparent;
    border-bottom: 4px solid transparent;
    transition: transform 0.15s;
    flex-shrink: 0;
  }

  .chevron.open {
    transform: rotate(90deg);
  }

  .head-id {
    font-size: 14px;
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
  }

  .head-label {
    font-size: 14px;
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .head-tag {
    font-size: 11px;
    color: var(--text-2);
    padding: 2px 10px;
    border-radius: 10px;
    background: var(--surface);
    border: 1px solid var(--border);
  }

  .key-mask {
    font-size: 13px;
    color: var(--green);
    background: rgba(34, 197, 94, 0.08);
    padding: 3px 10px;
    border-radius: 6px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 200px;
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
  }

  .head-actions {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .btn-icon {
    padding: 4px 10px;
    font-size: 12px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 6px;
    color: var(--text-2);
    cursor: pointer;
    transition: all 0.15s;
  }

  .btn-icon:hover {
    color: var(--text);
    border-color: var(--accent);
  }

  .btn-icon.danger:hover {
    color: var(--red);
    border-color: var(--red);
  }

  .card-body {
    padding: 0 16px 16px;
    border-top: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .field-row {
    display: flex;
    gap: 12px;
  }

  .field {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .field-label {
    font-size: 12px;
    color: var(--text-2);
    font-weight: 500;
  }

  .field input {
    width: 100%;
    font-size: 13px;
    padding: 8px 12px;
  }

  .body-actions {
    display: flex;
    justify-content: flex-end;
  }

  .btn {
    padding: 7px 16px;
    font-size: 13px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    color: var(--text);
    cursor: pointer;
  }

  .btn:hover { border-color: var(--accent); }

  .btn.primary {
    background: var(--accent);
    color: #fff;
    border-color: var(--accent);
  }

  .btn.primary:hover { background: var(--accent-hover); }

  .btn.sm { padding: 5px 12px; font-size: 12px; }

  .btn.ghost {
    background: transparent;
    border-color: var(--border);
    color: var(--text-2);
  }

  .btn.ghost:hover { color: var(--text); }

  .btn.danger {
    background: transparent;
    border-color: rgba(239, 68, 68, 0.3);
    color: var(--red);
  }

  .btn.danger:hover { background: rgba(239, 68, 68, 0.08); }

  .models-section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .models-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .models-title {
    font-size: 14px;
    font-weight: 600;
    color: var(--text);
  }

  .add-model-form {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    padding: 10px;
    background: var(--surface-2);
    border: 1px dashed var(--border);
    border-radius: 8px;
  }

  .add-model-form input,
  .add-model-form select {
    flex: 1;
    min-width: 120px;
    font-size: 13px;
  }

  .models-empty {
    font-size: 13px;
    color: var(--text-2);
    padding: 8px 0;
  }

  .model-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: 8px;
    border: 1px solid transparent;
    transition: background 0.15s, border-color 0.15s;
  }

  .model-row:hover {
    background: var(--surface-2);
    border-color: var(--border);
  }

  .model-name {
    font-size: 13px;
    font-weight: 500;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    flex: 0 1 auto;
    min-width: 0;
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

  .tag {
    flex-shrink: 0;
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 10px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    color: var(--text-2);
  }

  .model-row .btn-icon.danger {
    flex-shrink: 0;
  }

  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    color: var(--text-2);
    gap: 8px;
    padding: 40px 20px;
    text-align: center;
  }

  .empty p { font-size: 14px; }
  .empty .hint { font-size: 12px; }

  .panel-header {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 14px 20px;
    border-bottom: 1px solid var(--border);
    background: var(--surface);
    flex-shrink: 0;
  }

  .panel-header h1 {
    font-size: 16px;
    font-weight: 600;
    color: var(--text);
    flex: 1;
  }

  .header-sub {
    font-size: 13px;
    color: var(--text-2);
  }

  .back-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    padding: 0;
    background: transparent;
    color: var(--text-2);
    border-radius: 50%;
    border: none;
    cursor: pointer;
  }

  .back-btn:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .panel-content {
    flex: 1;
    overflow-y: auto;
    padding: 20px;
  }

  .panel-root {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--bg);
  }
</style>
