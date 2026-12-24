import { writable, derived } from "svelte/store";

const dict = {
  zh: {
    // Hub
    "nav.chat": "对话",
    "nav.keys": "密钥",
    "nav.models": "模型",
    "nav.usage": "用量",
    "nav.audit": "审计",
    "nav.settings": "设置",
    "hub.online": "在线",
    "hub.offline": "离线",
    "hub.providers": "个提供商",
    "hub.keys": "个密钥",

    // Chat
    "chat.title": "对话",
    "chat.clear": "清空",
    "chat.empty.title": "开始对话",
    "chat.empty.withKey": "在下方输入消息与 ",
    "chat.empty.noKey": "请先在密钥中配置 API Key",
    "chat.empty.noKeySuffix": " 聊天",
    "chat.role.user": "你",
    "chat.role.ai": "AI",
    "chat.input.waiting": "等待响应...",
    "chat.input.placeholder": "输入消息...",

    // Keys
    "keys.title": "API 密钥",
    "keys.configured": "已配置 {n} / {total}",
    "keys.noProviders": "未加载到提供商",
    "keys.daemonHint": "请确保 daemon 正在运行",
    "keys.set": "已设置",
    "keys.unset": "未设置",
    "keys.unconfigured": "未配置 ({n})",
    "keys.noEnv": "无需环境变量",
    "keys.setAction": "设置密钥",
    "keys.updateAction": "更新",
    "keys.modal.title": "设置密钥:",
    "keys.modal.apiKey": "API Key",
    "keys.modal.baseUrl": "Base URL(可选)",
    "keys.modal.cancel": "取消",
    "keys.modal.save": "保存",
    "keys.modal.saving": "保存中...",
    "keys.saved": "{p} 的密钥已保存",

    // Models
    "models.title": "模型",
    "models.summary": "已配置 {configured} / {total}",
    "models.configured": "已配置 ({n})",
    "models.configuredTag": "可用",
    "models.noneConfigured": "尚未配置任何密钥",
    "models.unconfigured": "未配置 ({n})",
    "models.allConfigured": "全部已配置",
    "models.refresh": "刷新",
    "models.filterPlaceholder": "筛选模型...",
    "models.loading": "加载模型中...",
    "models.loadFailed": "加载模型失败",
    "models.empty": "未找到模型",

    // Provider
    "provider.title": "提供商",
    "provider.configured": "已配置 {n} / {total}",
    "provider.noProviders": "未加载到提供商",
    "provider.daemonHint": "请确保 daemon 正在运行",
    "provider.setKey": "设置密钥",
    "provider.expand": "展开",
    "provider.collapse": "折叠",
    "provider.delete": "删除",
    "provider.deleteConfirm": "确定删除 {p} 的配置?",
    "provider.deleted": "{p} 已删除",
    "provider.apiKey": "API Key",
    "provider.baseUrl": "Base URL",
    "provider.save": "保存",
    "provider.saving": "保存中...",
    "provider.cancel": "取消",
    "provider.emptyKey": "API Key 不能为空",
    "provider.models": "模型",
    "provider.addModel": "添加模型",
    "provider.modelName": "模型名",
    "provider.modelUrl": "接口 URL",
    "provider.modelAdded": "模型已添加",
    "provider.modelDeleted": "模型已删除",
    "provider.noModels": "暂无模型",
    "provider.emptyModelName": "模型名不能为空",

    // Usage
    "usage.title": "用量",
    "usage.refresh": "刷新",
    "usage.reset": "重置",
    "usage.loading": "加载用量中...",
    "usage.loadFailed": "加载用量失败",
    "usage.empty": "暂无用量数据",
    "usage.emptyHint": "发送消息后即可查看统计",
    "usage.totalRequests": "总请求数",
    "usage.totalTokens": "总 Token 数",
    "usage.errors": "错误数",
    "usage.col.provider": "提供商",
    "usage.col.requests": "请求数",
    "usage.col.prompt": "提示",
    "usage.col.completion": "补全",
    "usage.col.total": "总计",
    "usage.col.errors": "错误",
    "usage.col.lastUsed": "上次使用",
    "usage.resetConfirm": "确定重置所有用量统计?",

    // Audit
    "audit.title": "审计日志",
    "audit.entries": "共 {n} 条",
    "audit.refresh": "刷新",
    "audit.loading": "加载审计日志中...",
    "audit.loadFailed": "加载审计日志失败",
    "audit.empty": "暂无审计记录",
    "audit.emptyHint": "发送请求后,活动会显示在这里",
    "audit.ok": "成功",
    "audit.fail": "失败",
    "audit.prompt": "提示",
    "audit.completion": "补全",
    "audit.session": "会话:",

    // Settings
    "settings.title": "设置",
    "settings.systemPrompt": "系统提示词",
    "settings.systemPromptHint": "会插入到每次新对话的开头",
    "settings.defaultModel": "默认模型",
    "settings.defaultModelHint": "新对话使用的模型,格式:provider:model",
    "settings.fallback": "降级链",
    "settings.fallbackHint": "当 provider 失败时,按顺序尝试这些备选 provider",
    "settings.add": "添加",
    "settings.fallbackEmpty": "尚未配置降级链",
    "settings.fallbackChainEmpty": "空",
    "settings.edit": "编辑",
    "settings.delete": "删除",
    "settings.provider": "提供商",
    "settings.chainLabel": "降级链(逗号分隔)",
    "settings.cancel": "取消",
    "settings.save": "保存",
    "settings.fallbackSaved": "{p} 的降级链已保存",
    "settings.fallbackDeleteConfirm": "确定删除 {p} 的降级链?",
    "settings.fallbackDeleted": "{p} 的降级链已删除",

    // Lang switch
    "lang.label": "中",
  },
  en: {
    "nav.chat": "Chat",
    "nav.keys": "Keys",
    "nav.models": "Models",
    "nav.usage": "Usage",
    "nav.audit": "Audit",
    "nav.settings": "Settings",
    "hub.online": "online",
    "hub.offline": "offline",
    "hub.providers": "providers",
    "hub.keys": "keys",

    "chat.title": "Chat",
    "chat.clear": "Clear",
    "chat.empty.title": "Start a conversation",
    "chat.empty.withKey": "Type a message below to chat with ",
    "chat.empty.noKey": "Configure an API key in Keys first",
    "chat.empty.noKeySuffix": "",
    "chat.role.user": "You",
    "chat.role.ai": "AI",
    "chat.input.waiting": "Waiting for response...",
    "chat.input.placeholder": "Type a message...",

    "keys.title": "API Keys",
    "keys.configured": "{n} of {total} configured",
    "keys.noProviders": "No providers loaded.",
    "keys.daemonHint": "Make sure the daemon is running.",
    "keys.set": "set",
    "keys.unset": "unset",
    "keys.unconfigured": "Not Configured ({n})",
    "keys.noEnv": "no env var required",
    "keys.setAction": "Set Key",
    "keys.updateAction": "Update",
    "keys.modal.title": "Set key for",
    "keys.modal.apiKey": "API Key",
    "keys.modal.baseUrl": "Base URL (optional)",
    "keys.modal.cancel": "Cancel",
    "keys.modal.save": "Save",
    "keys.modal.saving": "Saving...",
    "keys.saved": "Key for {p} saved",

    "models.title": "Models",
    "models.summary": "{configured} of {total} configured",
    "models.configured": "Configured ({n})",
    "models.configuredTag": "Ready",
    "models.noneConfigured": "No keys configured yet",
    "models.unconfigured": "Not Configured ({n})",
    "models.allConfigured": "All configured",
    "models.refresh": "Refresh",
    "models.filterPlaceholder": "Filter models...",
    "models.loading": "Loading models...",
    "models.loadFailed": "Failed to load models",
    "models.empty": "No models found",

    // Provider
    "provider.title": "Providers",
    "provider.configured": "{n} of {total} configured",
    "provider.noProviders": "No providers loaded.",
    "provider.daemonHint": "Make sure the daemon is running.",
    "provider.setKey": "Set Key",
    "provider.expand": "Expand",
    "provider.collapse": "Collapse",
    "provider.delete": "Delete",
    "provider.deleteConfirm": "Delete configuration for {p}?",
    "provider.deleted": "{p} deleted",
    "provider.apiKey": "API Key",
    "provider.baseUrl": "Base URL",
    "provider.save": "Save",
    "provider.saving": "Saving...",
    "provider.cancel": "Cancel",
    "provider.emptyKey": "API Key cannot be empty",
    "provider.models": "Models",
    "provider.addModel": "Add Model",
    "provider.modelName": "Model Name",
    "provider.modelUrl": "Interface URL",
    "provider.modelAdded": "Model added",
    "provider.modelDeleted": "Model deleted",
    "provider.noModels": "No models yet",
    "provider.emptyModelName": "Model name cannot be empty",

    "usage.title": "Usage",
    "usage.refresh": "Refresh",
    "usage.reset": "Reset",
    "usage.loading": "Loading usage...",
    "usage.loadFailed": "Failed to load usage",
    "usage.empty": "No usage data yet",
    "usage.emptyHint": "Send a chat message to see statistics",
    "usage.totalRequests": "Total Requests",
    "usage.totalTokens": "Total Tokens",
    "usage.errors": "Errors",
    "usage.col.provider": "Provider",
    "usage.col.requests": "Requests",
    "usage.col.prompt": "Prompt",
    "usage.col.completion": "Completion",
    "usage.col.total": "Total",
    "usage.col.errors": "Errors",
    "usage.col.lastUsed": "Last Used",
    "usage.resetConfirm": "Reset all usage statistics?",

    "audit.title": "Audit Log",
    "audit.entries": "{n} entries",
    "audit.refresh": "Refresh",
    "audit.loading": "Loading audit log...",
    "audit.loadFailed": "Failed to load audit log",
    "audit.empty": "No audit entries",
    "audit.emptyHint": "Activity will appear here after you send a request",
    "audit.ok": "ok",
    "audit.fail": "fail",
    "audit.prompt": "prompt",
    "audit.completion": "completion",
    "audit.session": "session:",

    "settings.title": "Settings",
    "settings.systemPrompt": "System Prompt",
    "settings.systemPromptHint": "Prepended to every new conversation.",
    "settings.defaultModel": "Default Model",
    "settings.defaultModelHint": "Model used for new chats. Format: provider:model.",
    "settings.fallback": "Fallback Chains",
    "settings.fallbackHint": "When a provider fails, retry on these providers in order.",
    "settings.add": "Add",
    "settings.fallbackEmpty": "No fallback chains configured.",
    "settings.fallbackChainEmpty": "empty",
    "settings.edit": "Edit",
    "settings.delete": "Delete",
    "settings.provider": "Provider",
    "settings.chainLabel": "Fallback chain (comma separated)",
    "settings.cancel": "Cancel",
    "settings.save": "Save",
    "settings.fallbackSaved": "Fallback for {p} saved",
    "settings.fallbackDeleteConfirm": "Delete fallback chain for {p}?",
    "settings.fallbackDeleted": "Fallback for {p} deleted",

    "lang.label": "EN",
  },
};

function getInitial() {
  if (typeof localStorage !== "undefined") {
    const v = localStorage.getItem("cortex-lang");
    if (v === "zh" || v === "en") return v;
  }
  return "zh";
}

export const lang = writable(getInitial());

lang.subscribe((v) => {
  if (typeof localStorage !== "undefined") {
    localStorage.setItem("cortex-lang", v);
  }
});

export function toggleLang() {
  lang.update((v) => (v === "zh" ? "en" : "zh"));
}

export const t = derived(lang, ($lang) => {
  const d = dict[$lang] || dict.zh;
  return (key, params) => {
    let s = d[key] ?? key;
    if (params) {
      for (const k in params) {
        s = s.replace(`{${k}}`, params[k]);
      }
    }
    return s;
  };
});
