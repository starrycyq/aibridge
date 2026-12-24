<script>
  import Icon from "./Icon.svelte";
  import { t } from "../i18n.js";

  let { daemonRunning = false, daemonPort = null, providers = [], keys = {}, onNavigate } = $props();

  const nodes = [
    { id: "chat", icon: "chat", label: "对话" },
    { id: "keys", icon: "key", label: "密钥" },
    { id: "usage", icon: "usage", label: "用量" },
    { id: "audit", icon: "audit", label: "审计" },
    { id: "settings", icon: "settings", label: "设置" },
  ];

  let configuredCount = $derived(Object.keys(keys).length);
</script>

<div class="hub">
  <header class="hub-header">
    <div class="brand-block">
      <div class="logo"><Icon name="logo" size={28} /></div>
      <div class="brand-text">
        <span class="brand-name">aibridge</span>
        <span class="brand-status" class:online={daemonRunning}>
          <span class="dot" class:online={daemonRunning}></span>
          {daemonRunning ? `在线 :${daemonPort}` : "离线"}
        </span>
      </div>
    </div>
    <div class="hub-meta">
      <span>{providers.length} 提供商</span>
      <span class="sep">·</span>
      <span>{configuredCount} 密钥</span>
    </div>
  </header>

  <div class="grid">
    {#each nodes as node}
      <button class="card" onclick={() => onNavigate(node.id)}>
        <div class="card-icon"><Icon name={node.icon} size={24} /></div>
        <span class="card-label">{node.label}</span>
        {#if node.id === "keys" && configuredCount > 0}
          <span class="card-badge">{configuredCount}</span>
        {/if}
      </button>
    {/each}
  </div>
</div>

<style>
  .hub {
    display: flex;
    flex-direction: column;
    height: 100%;
    padding: 32px 40px;
    gap: 32px;
    overflow-y: auto;
  }

  .hub-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .brand-block {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .logo {
    width: 48px;
    height: 48px;
    border-radius: 12px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--accent);
    color: #fff;
    flex-shrink: 0;
  }

  .brand-text {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .brand-name {
    font-size: 18px;
    font-weight: 700;
    color: var(--text);
    letter-spacing: -0.3px;
  }

  .brand-status {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12px;
    color: var(--text-2);
  }

  .brand-status.online {
    color: var(--green);
  }

  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--red);
  }

  .dot.online {
    background: var(--green);
    box-shadow: 0 0 8px var(--green);
  }

  .hub-meta {
    font-size: 13px;
    color: var(--text-2);
    display: flex;
    gap: 6px;
  }

  .sep {
    opacity: 0.4;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: 16px;
    max-width: 800px;
  }

  .card {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 28px 20px;
    border-radius: 14px;
    background: var(--surface);
    border: 1px solid var(--border);
    color: var(--text);
    transition: border-color 0.15s, box-shadow 0.15s, transform 0.15s;
    position: relative;
  }

  .card:hover {
    border-color: var(--accent);
    box-shadow: 0 4px 16px rgba(99, 102, 241, 0.12);
    transform: translateY(-2px);
  }

  .card-icon {
    color: var(--accent);
    display: flex;
  }

  .card-label {
    font-size: 14px;
    font-weight: 500;
    color: var(--text);
  }

  .card-badge {
    position: absolute;
    top: 10px;
    right: 10px;
    min-width: 20px;
    height: 20px;
    border-radius: 10px;
    background: var(--accent);
    color: #fff;
    font-size: 11px;
    font-weight: 600;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0 6px;
  }
</style>
