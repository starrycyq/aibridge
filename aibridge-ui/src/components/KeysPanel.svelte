<script>
  import Icon from "./Icon.svelte";
  import { t } from "../i18n.js";
  import { fetch } from "@tauri-apps/plugin-http";

  let { apiBase = null, providers = [], keys = {}, onRefresh, onBack } = $props();

  let activeProvider = $state(null);
  let keyValue = $state("");
  let baseUrlValue = $state("");
  let saving = $state(false);
  let toast = $state("");

  let configuredCount = $derived(Object.keys(keys).length);

  function openSet(providerId) {
    activeProvider = providerId;
    keyValue = "";
    baseUrlValue = "";
    toast = "";
  }

  function cancelSet() {
    activeProvider = null;
    keyValue = "";
    baseUrlValue = "";
  }

  async function saveKey() {
    if (!activeProvider || !keyValue.trim() || !apiBase) return;
    saving = true;
    try {
      await fetch(`${apiBase}/keys`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          provider: activeProvider,
          key: keyValue.trim(),
          base_url: baseUrlValue.trim() || null,
        }),
      });
      await onRefresh();
      toast = $t("keys.saved", { p: activeProvider });
      activeProvider = null;
      keyValue = "";
      baseUrlValue = "";
      setTimeout(() => (toast = ""), 2500);
    } catch (e) {
      toast = `Error: ${e}`;
    }
    saving = false;
  }
</script>

<div class="panel-root">
  <header class="panel-header">
    <button class="back-btn" onclick={onBack} aria-label="Back">
      <Icon name="back" size={18} />
    </button>
    <h1>{$t("keys.title")}</h1>
    <span class="header-sub">{$t("keys.configured", { n: configuredCount, total: providers.length })}</span>
  </header>

  <div class="panel-content">
    {#if toast}
      <div class="toast">{toast}</div>
    {/if}

    {#if providers.length === 0}
      <div class="empty">
        <p>{$t("keys.noProviders")}</p>
        <p class="hint">{$t("keys.daemonHint")}</p>
      </div>
    {:else}
      <div class="provider-grid">
        {#each providers as p}
          <div class="provider-card" class:configured={keys[p.id]}>
            <div class="provider-head">
              <div class="provider-name mono">{p.id}</div>
              {#if keys[p.id]}
                <span class="tag ok"><Icon name="check" size={11} /> {$t("keys.set")}</span>
              {:else}
                <span class="tag">{$t("keys.unset")}</span>
              {/if}
            </div>
            <div class="provider-env">{p.env_var || $t("keys.noEnv")}</div>
            {#if keys[p.id]}
              <div class="key-masked mono">{keys[p.id]}</div>
            {/if}
            <button class="btn sm" onclick={() => openSet(p.id)}>
              {keys[p.id] ? $t("keys.updateAction") : $t("keys.setAction")}
            </button>
          </div>
        {/each}
      </div>
    {/if}
  </div>

  {#if activeProvider}
    <div
      class="modal-overlay"
      role="button"
      tabindex="0"
      onclick={cancelSet}
      onkeydown={(e) => { if (e.key === "Escape") cancelSet(); }}
    >
      <div
        class="modal"
        role="dialog"
        aria-modal="true"
        tabindex="-1"
        onclick={(e) => e.stopPropagation()}
        onkeydown={(e) => e.stopPropagation()}
      >
        <div class="modal-title">{$t("keys.modal.title")} <span class="mono accent">{activeProvider}</span></div>
        <label>{$t("keys.modal.apiKey")}
          <input type="password" bind:value={keyValue} placeholder="sk-..." />
        </label>
        <label>{$t("keys.modal.baseUrl")}
          <input type="text" bind:value={baseUrlValue} placeholder="https://api.example.com/v1" />
        </label>
        <div class="modal-actions">
          <button class="btn ghost" onclick={cancelSet} disabled={saving}>{$t("keys.modal.cancel")}</button>
          <button class="btn primary" onclick={saveKey} disabled={!keyValue.trim() || saving}>
            {saving ? $t("keys.modal.saving") : $t("keys.modal.save")}
          </button>
        </div>
      </div>
    </div>
  {/if}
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

  .provider-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
    gap: 12px;
  }

  .provider-card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    transition: border-color 0.15s;
  }

  .provider-card.configured {
    border-color: rgba(34, 197, 94, 0.25);
  }

  .provider-card:hover {
    border-color: var(--accent);
  }

  .provider-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .provider-name {
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
  }

  .provider-env {
    font-size: 10px;
    color: var(--text-2);
  }

  .key-masked {
    font-size: 11px;
    color: var(--green);
    background: rgba(34, 197, 94, 0.08);
    padding: 4px 8px;
    border-radius: var(--radius-sm);
    word-break: break-all;
  }

  .provider-card .btn {
    align-self: flex-start;
    margin-top: 4px;
  }

  .modal-overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.55);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 50;
    backdrop-filter: blur(4px);
    -webkit-backdrop-filter: blur(4px);
  }

  .modal {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 20px;
    width: 380px;
    max-width: 90vw;
    display: flex;
    flex-direction: column;
    gap: 8px;
    box-shadow: 0 16px 48px rgba(0, 0, 0, 0.5);
  }

  .modal-title {
    font-size: 14px;
    font-weight: 600;
    margin-bottom: 8px;
  }

  .accent { color: var(--accent); }

  .modal label {
    font-size: 11px;
    color: var(--text-2);
    margin-top: 6px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .modal input {
    width: 100%;
  }

  .modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 12px;
  }
</style>
