<script>
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import { t } from "../i18n.js";

  let { apiBase = null, onBack } = $props();

  let models = $state([]);
  let loading = $state(true);
  let filter = $state("");
  let error = $state("");

  async function loadModels() {
    if (!apiBase) {
      loading = false;
      return;
    }
    loading = true;
    error = "";
    try {
      const resp = await fetch(`${apiBase}/v1/models`);
      const data = await resp.json();
      models = data.data || [];
    } catch (e) {
      error = String(e);
    }
    loading = false;
  }

  let filtered = $derived(
    filter.trim()
      ? models.filter(
          (m) =>
            m.id.toLowerCase().includes(filter.toLowerCase()) ||
            (m.provider || "").toLowerCase().includes(filter.toLowerCase())
        )
      : models
  );

  onMount(loadModels);
</script>

<div class="panel-root">
  <header class="panel-header">
    <button class="back-btn" onclick={onBack} aria-label="Back">
      <Icon name="back" size={18} />
    </button>
    <h1>{$t("models.title")}</h1>
    <span class="header-sub">{$t("models.available", { n: models.length })}</span>
    <button class="btn ghost sm" onclick={loadModels} disabled={loading}>
      <Icon name="refresh" size={13} /> {$t("models.refresh")}
    </button>
  </header>

  <div class="panel-content">
    <input class="filter" type="text" bind:value={filter} placeholder={$t("models.filterPlaceholder")} />

    {#if loading}
      <div class="empty"><p>{$t("models.loading")}</p></div>
    {:else if error}
      <div class="empty">
        <p>{$t("models.loadFailed")}</p>
        <p class="hint">{error}</p>
      </div>
    {:else if filtered.length === 0}
      <div class="empty"><p>{$t("models.empty")}</p></div>
    {:else}
      <div class="model-list">
        {#each filtered as m}
          <div class="model-row">
            <span class="model-icon"><Icon name="models" size={16} /></span>
            <div class="model-info">
              <div class="model-id mono">{m.id}</div>
              <div class="model-provider">{m.provider}</div>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .filter {
    width: 100%;
    margin-bottom: 16px;
  }

  .model-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .model-row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid transparent;
    transition: border-color 0.15s, background 0.15s;
  }

  .model-row:hover {
    background: var(--surface);
    border-color: var(--border);
  }

  .model-icon {
    color: var(--accent);
    display: flex;
  }

  .model-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .model-id {
    font-size: 13px;
    color: var(--text);
  }

  .model-provider {
    font-size: 11px;
    color: var(--text-2);
  }
</style>
