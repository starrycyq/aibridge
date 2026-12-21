<script>
  import { onMount } from "svelte";
  import { fetch } from "@tauri-apps/plugin-http";
  import Icon from "./Icon.svelte";
  import { t } from "../i18n.js";

  let { apiBase = null, onBack } = $props();

  let stats = $state(null);
  let loading = $state(true);
  let error = $state("");

  async function loadUsage() {
    if (!apiBase) {
      loading = false;
      return;
    }
    loading = true;
    error = "";
    try {
      const resp = await fetch(`${apiBase}/usage`);
      const data = await resp.json();
      stats = data;
    } catch (e) {
      error = String(e);
    }
    loading = false;
  }

  async function resetUsage() {
    if (!apiBase) return;
    if (!confirm($t("usage.resetConfirm"))) return;
    try {
      await fetch(`${apiBase}/usage`, { method: "DELETE" });
      await loadUsage();
    } catch (e) {
      error = String(e);
    }
  }

  let providers = $derived(stats?.providers ? Object.entries(stats.providers) : []);
  let totalRequests = $derived(providers.reduce((s, [, u]) => s + (u.requests || 0), 0));
  let totalTokens = $derived(providers.reduce((s, [, u]) => s + (u.total_tokens || 0), 0));
  let totalErrors = $derived(providers.reduce((s, [, u]) => s + (u.errors || 0), 0));

  onMount(loadUsage);
</script>

<div class="panel-root">
  <header class="panel-header">
    <button class="back-btn" onclick={onBack} aria-label="Back">
      <Icon name="back" size={18} />
    </button>
    <h1>{$t("usage.title")}</h1>
    <button class="btn ghost sm" onclick={loadUsage} disabled={loading}>
      <Icon name="refresh" size={13} /> {$t("usage.refresh")}
    </button>
    <button class="btn danger sm" onclick={resetUsage} disabled={loading || providers.length === 0}>
      <Icon name="trash" size={13} /> {$t("usage.reset")}
    </button>
  </header>

  <div class="panel-content">
    {#if loading}
      <div class="empty"><p>{$t("usage.loading")}</p></div>
    {:else if error}
      <div class="empty">
        <p>{$t("usage.loadFailed")}</p>
        <p class="hint">{error}</p>
      </div>
    {:else if providers.length === 0}
      <div class="empty">
        <div class="empty-icon"><Icon name="usage" size={44} /></div>
        <p>{$t("usage.empty")}</p>
        <p class="hint">{$t("usage.emptyHint")}</p>
      </div>
    {:else}
      <div class="summary">
        <div class="stat">
          <div class="stat-value">{totalRequests}</div>
          <div class="stat-label">{$t("usage.totalRequests")}</div>
        </div>
        <div class="stat">
          <div class="stat-value">{totalTokens.toLocaleString()}</div>
          <div class="stat-label">{$t("usage.totalTokens")}</div>
        </div>
        <div class="stat">
          <div class="stat-value err">{totalErrors}</div>
          <div class="stat-label">{$t("usage.errors")}</div>
        </div>
      </div>

      <table>
        <thead>
          <tr>
            <th>{$t("usage.col.provider")}</th>
            <th class="num">{$t("usage.col.requests")}</th>
            <th class="num">{$t("usage.col.prompt")}</th>
            <th class="num">{$t("usage.col.completion")}</th>
            <th class="num">{$t("usage.col.total")}</th>
            <th class="num">{$t("usage.col.errors")}</th>
            <th>{$t("usage.col.lastUsed")}</th>
          </tr>
        </thead>
        <tbody>
          {#each providers as [name, u]}
            <tr>
              <td class="mono">{name}</td>
              <td class="num">{u.requests}</td>
              <td class="num">{u.prompt_tokens}</td>
              <td class="num">{u.completion_tokens}</td>
              <td class="num">{u.total_tokens}</td>
              <td class="num" class:err={u.errors > 0}>{u.errors}</td>
              <td class="muted">
                {u.last_used ? new Date(u.last_used * 1000).toLocaleString() : "—"}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>
</div>

<style>
  .empty-icon {
    color: var(--accent);
    opacity: 0.7;
    margin-bottom: 4px;
  }

  .summary {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
    margin-bottom: 20px;
  }

  .stat {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 14px 16px;
  }

  .stat-value {
    font-size: 22px;
    font-weight: 600;
    color: var(--text);
  }

  .stat-value.err {
    color: var(--red);
  }

  .stat-label {
    font-size: 11px;
    color: var(--text-2);
    margin-top: 4px;
    letter-spacing: 0.3px;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
  }

  th,
  td {
    text-align: left;
    padding: 9px 10px;
    border-bottom: 1px solid var(--border);
  }

  th {
    font-size: 10px;
    font-weight: 600;
    color: var(--text-2);
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }

  td.num,
  th.num {
    text-align: right;
  }

  td.err {
    color: var(--red);
    font-weight: 600;
  }

  tbody tr:hover {
    background: var(--surface);
  }
</style>
