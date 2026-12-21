<script>
  import { onMount } from "svelte";
  import { fetch } from "@tauri-apps/plugin-http";
  import Icon from "./Icon.svelte";
  import { t } from "../i18n.js";

  let { apiBase = null, onBack } = $props();

  let entries = $state([]);
  let loading = $state(true);
  let error = $state("");
  let limit = $state(50);

  async function loadAudit() {
    if (!apiBase) {
      loading = false;
      return;
    }
    loading = true;
    error = "";
    try {
      const resp = await fetch(`${apiBase}/audit?limit=${limit}`);
      const data = await resp.json();
      entries = data.entries || [];
    } catch (e) {
      error = String(e);
    }
    loading = false;
  }

  onMount(loadAudit);
</script>

<div class="panel-root">
  <header class="panel-header">
    <button class="back-btn" onclick={onBack} aria-label="Back">
      <Icon name="back" size={18} />
    </button>
    <h1>{$t("audit.title")}</h1>
    <span class="header-sub">{$t("audit.entries", { n: entries.length })}</span>
    <button class="btn ghost sm" onclick={loadAudit} disabled={loading}>
      <Icon name="refresh" size={13} /> {$t("audit.refresh")}
    </button>
  </header>

  <div class="panel-content">
    {#if loading}
      <div class="empty"><p>{$t("audit.loading")}</p></div>
    {:else if error}
      <div class="empty">
        <p>{$t("audit.loadFailed")}</p>
        <p class="hint">{error}</p>
      </div>
    {:else if entries.length === 0}
      <div class="empty">
        <div class="empty-icon"><Icon name="audit" size={44} /></div>
        <p>{$t("audit.empty")}</p>
        <p class="hint">{$t("audit.emptyHint")}</p>
      </div>
    {:else}
      <div class="timeline">
        {#each entries as e}
          <div class="entry" class:fail={!e.success}>
            <div class="entry-dot" class:ok={e.success} class:bad={!e.success}></div>
            <div class="entry-body">
              <div class="entry-head">
                <span class="mono provider">{e.provider}</span>
                <span class="muted model">{e.model}</span>
                <span class="tag" class:ok={e.success} class:bad={!e.success}>
                  {e.success ? $t("audit.ok") : $t("audit.fail")}
                </span>
              </div>
              <div class="entry-meta">
                <span class="meta-item">
                  <Icon name="clock" size={11} />
                  {new Date(e.timestamp * 1000).toLocaleString()}
                </span>
                <span class="meta-item">{e.duration_ms}ms</span>
                {#if e.prompt_tokens != null}
                  <span class="meta-item">{$t("audit.prompt")} {e.prompt_tokens}</span>
                {/if}
                {#if e.completion_tokens != null}
                  <span class="meta-item">{$t("audit.completion")} {e.completion_tokens}</span>
                {/if}
                {#if e.session}
                  <span class="meta-item muted">{$t("audit.session")} {e.session}</span>
                {/if}
              </div>
              {#if e.error}
                <div class="entry-error">{e.error}</div>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .empty-icon {
    color: var(--accent);
    opacity: 0.7;
    margin-bottom: 4px;
  }

  .timeline {
    display: flex;
    flex-direction: column;
    gap: 0;
    position: relative;
  }

  .entry {
    display: flex;
    gap: 14px;
    padding: 12px 0 18px 0;
    position: relative;
  }

  .entry::before {
    content: "";
    position: absolute;
    left: 5px;
    top: 22px;
    bottom: -6px;
    width: 1px;
    background: var(--border);
  }

  .entry:last-child::before {
    display: none;
  }

  .entry-dot {
    width: 11px;
    height: 11px;
    border-radius: 50%;
    margin-top: 6px;
    flex-shrink: 0;
    z-index: 1;
    border: 2px solid var(--bg);
  }

  .entry-dot.ok {
    background: var(--green);
    box-shadow: 0 0 0 1px rgba(34, 197, 94, 0.4);
  }

  .entry-dot.bad {
    background: var(--red);
    box-shadow: 0 0 0 1px rgba(239, 68, 68, 0.4);
  }

  .entry-body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .entry-head {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .entry-head .provider {
    font-weight: 600;
    color: var(--text);
    font-size: 13px;
  }

  .entry-head .model {
    font-size: 11px;
  }

  .entry-meta {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
    font-size: 11px;
    color: var(--text-2);
  }

  .meta-item {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }

  .entry-error {
    font-size: 11px;
    color: var(--red);
    background: rgba(239, 68, 68, 0.08);
    border: 1px solid rgba(239, 68, 68, 0.2);
    padding: 6px 10px;
    border-radius: var(--radius-sm);
    font-family: "SFMono-Regular", "Menlo", "Consolas", monospace;
    word-break: break-word;
  }
</style>
