<script>
  import Icon from "./Icon.svelte";
  import { t } from "../i18n.js";

  let { daemonRunning = false, daemonPort = null, providers = [], keys = {}, onNavigate } = $props();

  const nodes = [
    { id: "chat", icon: "chat" },
    { id: "keys", icon: "key" },
    { id: "models", icon: "models" },
    { id: "usage", icon: "usage" },
    { id: "audit", icon: "audit" },
    { id: "settings", icon: "settings" },
  ];

  // 6 nodes evenly spaced at 60° intervals, starting from the top (-90°)
  const radius = 180;
  const positions = nodes.map((_, i) => {
    const angle = (-90 + i * 60) * (Math.PI / 180);
    return {
      x: Math.cos(angle) * radius,
      y: Math.sin(angle) * radius,
    };
  });

  let configuredCount = $derived(Object.keys(keys).length);
  let providerCount = $derived(providers.length);
</script>

<div class="hub">
  <!-- Spoke lines from center to each node -->
  <svg class="spokes" viewBox="-240 -240 480 480" preserveAspectRatio="xMidYMid meet" aria-hidden="true">
    {#each positions as pos}
      <line x1="0" y1="0" x2={pos.x} y2={pos.y} />
    {/each}
    <circle cx="0" cy="0" r="180" class="ring" />
    <circle cx="0" cy="0" r="80" class="ring inner" />
  </svg>

  <!-- Center: cortex logo + daemon status -->
  <div class="center">
    <div class="logo-ring" class:online={daemonRunning}>
      <Icon name="logo" size={42} />
    </div>
    <div class="brand">cortex</div>
    <div class="status" class:online={daemonRunning}>
      <span class="status-dot" class:online={daemonRunning}></span>
      {daemonRunning ? `${$t("hub.online")} :${daemonPort}` : $t("hub.offline")}
    </div>
    <div class="meta">
      <span>{providerCount} {$t("hub.providers")}</span>
      <span class="sep">·</span>
      <span>{configuredCount} {$t("hub.keys")}</span>
    </div>
  </div>

  <!-- 6 radial nodes -->
  {#each nodes as node, i}
    <button
      class="node"
      style="--tx: {positions[i].x}px; --ty: {positions[i].y}px;"
      onclick={() => onNavigate(node.id)}
      aria-label={$t(`nav.${node.id}`)}
    >
      <span class="node-icon"><Icon name={node.icon} size={26} /></span>
      <span class="node-label">{$t(`nav.${node.id}`)}</span>
      {#if node.id === "keys" && configuredCount > 0}
        <span class="node-badge">{configuredCount}</span>
      {/if}
    </button>
  {/each}
</div>

<style>
  .hub {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
  }

  .spokes {
    position: absolute;
    width: 520px;
    height: 520px;
    pointer-events: none;
    opacity: 0.65;
  }

  .spokes line {
    stroke: var(--border);
    stroke-width: 1;
    stroke-dasharray: 3 5;
  }

  .spokes .ring {
    fill: none;
    stroke: var(--border);
    stroke-width: 1;
    stroke-dasharray: 2 6;
    opacity: 0.5;
  }

  .spokes .ring.inner {
    opacity: 0.35;
  }

  .center {
    position: absolute;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    z-index: 2;
  }

  .logo-ring {
    width: 116px;
    height: 116px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(99, 102, 241, 0.08);
    border: 1px solid var(--border);
    color: var(--accent);
    backdrop-filter: blur(14px);
    -webkit-backdrop-filter: blur(14px);
    box-shadow:
      0 0 0 1px rgba(99, 102, 241, 0.08),
      inset 0 0 24px rgba(99, 102, 241, 0.06);
    transition: all 0.3s;
  }

  .logo-ring.online {
    border-color: rgba(99, 102, 241, 0.45);
    box-shadow:
      0 0 32px rgba(99, 102, 241, 0.28),
      inset 0 0 24px rgba(99, 102, 241, 0.12);
  }

  .brand {
    font-size: 20px;
    font-weight: 600;
    letter-spacing: 0.6px;
    color: var(--text);
    margin-top: 6px;
  }

  .status {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--text-2);
    padding: 3px 10px;
    border-radius: 10px;
    background: var(--surface);
    border: 1px solid var(--border);
  }

  .status.online {
    color: var(--green);
    border-color: rgba(34, 197, 94, 0.3);
  }

  .status-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--red);
  }

  .status-dot.online {
    background: var(--green);
    box-shadow: 0 0 6px var(--green);
  }

  .meta {
    font-size: 10px;
    color: var(--text-2);
    display: flex;
    gap: 6px;
    align-items: center;
    margin-top: 2px;
  }

  .meta .sep {
    opacity: 0.5;
  }

  .node {
    position: absolute;
    width: 92px;
    height: 92px;
    border-radius: 50%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 4px;
    background: var(--glass);
    border: 1px solid var(--border);
    color: var(--text);
    padding: 0;
    backdrop-filter: blur(14px);
    -webkit-backdrop-filter: blur(14px);
    transition:
      border-color 0.2s,
      box-shadow 0.2s,
      color 0.2s,
      transform 0.2s;
    transform: translate(var(--tx), var(--ty));
    z-index: 3;
  }

  .node:hover {
    border-color: var(--accent);
    color: #fff;
    box-shadow:
      0 0 24px rgba(99, 102, 241, 0.35),
      0 0 0 1px rgba(99, 102, 241, 0.3);
    transform: translate(var(--tx), var(--ty)) scale(1.06);
  }

  .node-icon {
    color: var(--accent);
    display: flex;
  }

  .node:hover .node-icon {
    color: #a5b4fc;
  }

  .node-label {
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 0.3px;
  }

  .node-badge {
    position: absolute;
    top: 6px;
    right: 6px;
    min-width: 18px;
    height: 18px;
    border-radius: 9px;
    background: var(--accent);
    color: #fff;
    font-size: 10px;
    font-weight: 600;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0 5px;
    border: 2px solid var(--bg);
  }

  @media (max-height: 560px) {
    .spokes { width: 420px; height: 420px; }
  }
</style>
