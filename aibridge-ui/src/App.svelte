<script>
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { fetch } from "@tauri-apps/plugin-http";

  import Hub from "./components/Hub.svelte";
  import ChatPanel from "./components/ChatPanel.svelte";
  import KeysPanel from "./components/KeysPanel.svelte";
  import ModelsPanel from "./components/ModelsPanel.svelte";
  import UsagePanel from "./components/UsagePanel.svelte";
  import AuditPanel from "./components/AuditPanel.svelte";
  import SettingsPanel from "./components/SettingsPanel.svelte";
  import { lang, toggleLang, t } from "./i18n.js";

  let daemonPort = $state(null);
  let daemonRunning = $state(false);
  let providers = $state([]);
  let keys = $state({});
  let view = $state("hub");
  let systemPrompt = $state("You are a helpful assistant.");
  let selectedModel = $state("openai:gpt-4o");
  let bootError = $state("");

  let apiBase = $derived(daemonPort ? `http://127.0.0.1:${daemonPort}` : null);

  async function api(path, opts = {}) {
    if (!apiBase) throw new Error("Daemon not running");
    const resp = await fetch(`${apiBase}${path}`, {
      headers: { "Content-Type": "application/json" },
      ...opts,
    });
    return resp.json();
  }

  async function loadProviders() {
    try {
      const data = await api("/providers");
      providers = data.providers || [];
    } catch (e) {
      console.error("Failed to load providers:", e);
    }
  }

  async function loadKeys() {
    try {
      const data = await api("/keys");
      keys = data.keys || {};
    } catch (e) {
      console.error("Failed to load keys:", e);
    }
  }

  async function refreshKeys() {
    await loadKeys();
    await loadProviders();
  }

  async function startDaemon() {
    bootError = "";
    try {
      daemonPort = await invoke("start_daemon");
      daemonRunning = true;
      await loadProviders();
      await loadKeys();
    } catch (e) {
      console.error("Failed to start daemon:", e);
      bootError = String(e);
    }
  }

  async function checkDaemon() {
    bootError = "";
    try {
      const port = await invoke("daemon_port");
      if (port) {
        daemonPort = port;
        daemonRunning = true;
        await loadProviders();
        await loadKeys();
      } else {
        await startDaemon();
      }
    } catch (e) {
      await startDaemon();
    }
  }

  function navigate(target) {
    view = target;
  }

  function back() {
    view = "hub";
  }

  onMount(checkDaemon);
</script>

{#if view === "hub"}
  <Hub
    {daemonRunning}
    {daemonPort}
    {providers}
    {keys}
    onNavigate={navigate}
  />
{:else if view === "chat"}
  <ChatPanel
    {apiBase}
    {daemonRunning}
    bind:systemPrompt
    bind:selectedModel
    {providers}
    {keys}
    onBack={back}
  />
{:else if view === "keys"}
  <KeysPanel {apiBase} {providers} {keys} onRefresh={refreshKeys} onBack={back} />
{:else if view === "models"}
  <ModelsPanel {apiBase} {keys} onBack={back} />
{:else if view === "usage"}
  <UsagePanel {apiBase} onBack={back} />
{:else if view === "audit"}
  <AuditPanel {apiBase} onBack={back} />
{:else if view === "settings"}
  <SettingsPanel
    {apiBase}
    bind:systemPrompt
    bind:selectedModel
    {providers}
    {keys}
    onBack={back}
  />
{/if}

<button class="lang-switch" onclick={toggleLang} aria-label="Switch language" title={$lang === "zh" ? "切换到 English" : "Switch to 中文"}>
  {$t("lang.label")}
</button>

<style>
  :global(body) {
    overflow: hidden;
  }

  .lang-switch {
    position: fixed;
    top: 12px;
    right: 14px;
    z-index: 100;
    width: 32px;
    height: 32px;
    padding: 0;
    border-radius: 50%;
    background: var(--glass);
    border: 1px solid var(--border);
    color: var(--text);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.3px;
    backdrop-filter: blur(14px);
    -webkit-backdrop-filter: blur(14px);
    transition: border-color 0.15s, color 0.15s, transform 0.15s;
  }

  .lang-switch:hover {
    border-color: var(--accent);
    color: #fff;
    transform: scale(1.06);
  }
</style>
