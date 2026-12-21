<script>
  import Icon from "./Icon.svelte";
  import { t } from "../i18n.js";

  let { api = null, providers = [], keys = {}, onRefresh, onBack } = $props();

  let activeProvider = $state(null);
  let keyValue = $state("");
  let baseUrlValue = $state("");
  let saving = $state(false);
  let toast = $state("");

  let configured = $derived(
    providers.filter((p) => keys[p.id])
  );
  let unconfigured = $derived(
    providers.filter((p) => !keys[p.id])
  );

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
    if (!activeProvider || !keyValue.trim() || !api) return;
    saving = true;
    try {
      await api(`/keys`, {
        method: "POST",
        body: {
          provider: activeProvider,
          key: keyValue.trim(),
          base_url: baseUrlValue.trim() || null,
        },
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
    <span class="header-sub">{$t("keys.configured", { n: configured.length, total: providers.length })}</span>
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
      <div class="columns">
        <!-- 已配置 -->
        <section class="column">
          <div class="column-head">
            <span class="column-title">{$t("keys.configured", { n: configured.length })}</span>
            <span class="tag ok">{$t("keys.set")}</span>
          </div>
          {#each configured as p}
            <div class="provider-row">
              <div class="provider-info">
                <div class="provider-name mono">{p.id}</div>
                <div class="provider-env">{p.env_var || $t("keys.noEnv")}</div>
                {#if keys[p.id]}
                  <div class="key-masked mono">{keys[p.id]}</div>
                {/if}
              </div>
              <button class="btn sm" onclick={() => openSet(p.id)}>{$t("keys.updateAction")}</button>
            </div>
          {/each}
        </section>

        <!-- 未配置 -->
        <section class="column">
          <div class="column-head">
            <span class="column-title">{$t("keys.unconfigured", { n: unconfigured.length })}</span>
          </div>
          {#each unconfigured as p}
            <div class="provider-row unconfigured">
              <div class="provider-info">
                <div class="provider-name mono">{p.id}</div>
                <div class="provider-env">{p.env_var || $t("keys.noEnv")}</div>
              </div>
              <button class="btn sm" onclick={() => openSet(p.id)}>{$t("keys.setAction")}</button>
            </div>
          {/each}
        </section>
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
    color: var(--accent);
    padding: 8px 14px;
    border-radius: var(--radius-sm);
    font-size: 12px;
    margin-bottom: 16px;
  }

  .columns {
    display: flex;
    gap: 20px;
    height: 100%;
  }

  .column {
    flex: 1;
    min-width: 0;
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

  .provider-env {
    font-size: 10px;
    color: var(--text-2);
  }

  .key-masked {
    font-size: 10px;
    color: var(--green);
    background: rgba(34, 197, 94, 0.08);
    padding: 3px 6px;
    border-radius: var(--radius-sm);
    word-break: break-all;
    margin-top: 2px;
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
