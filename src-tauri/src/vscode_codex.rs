use crate::codex_desktop::CodexModelCatalogProjection;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

const PATCH_SCRIPT_FILENAME: &str = "ccswitch-vscode-codex-model-picker.js";
const PATCH_SCRIPT_SRC: &str = "./assets/ccswitch-vscode-codex-model-picker.js";
const INJECTION_MARKER: &str = "<!-- CCSWITCHMULTI-VSCODE-CODEX-MODEL-PICKER -->";

fn injection_block() -> String {
    format!("{INJECTION_MARKER}\n<script type=\"module\" src=\"{PATCH_SCRIPT_SRC}\"></script>")
}

fn build_vscode_model_picker_patch_script(catalog: &CodexModelCatalogProjection) -> String {
    let payload = serde_json::to_string(catalog).unwrap_or_else(|_| "{}".to_string());
    format!(
        r#"
(() => {{
  const payload = {payload};
  const patchKey = "__ccSwitchVscodeCodexModelPickerV1";
  const state = window[patchKey] || {{ errors: [] }};
  if (state.installed) return;
  state.installed = true;
  window[patchKey] = state;

  const reasoningEfforts = () => ["low", "medium", "high", "xhigh"].map((reasoningEffort) => ({{
    reasoningEffort,
    description: `${{reasoningEffort}} effort`,
  }}));
  const modelNames = () => Array.from(new Set(
    [payload.defaultModel, ...(payload.modelNames || [])]
      .filter((name) => typeof name === "string" && name.trim())
      .map((name) => name.trim()),
  ));
  const isModelArray = (value, allowEmpty = false) =>
    Array.isArray(value) &&
    (allowEmpty || value.length > 0) &&
    value.every((item) => item && typeof item === "object" && typeof item.model === "string");
  const descriptorFor = (name) => {{
    const existing = (payload.models || []).find(
      (model) => model && (model.model === name || model.slug === name || model.id === name || model.name === name),
    ) || {{}};
    const displayName = existing.displayName || existing.display_name || name;
    return {{
      ...existing,
      model: name,
      id: name,
      slug: name,
      name,
      displayName,
      hidden: false,
      isDefault: name === payload.defaultModel,
      defaultReasoningEffort: existing.defaultReasoningEffort || existing.default_reasoning_effort || "medium",
      supportedReasoningEfforts: existing.supportedReasoningEfforts || reasoningEfforts(),
    }};
  }};
  const patchModelArray = (models, allowEmpty = false) => {{
    if (!isModelArray(models, allowEmpty)) return false;
    const known = new Map(models.map((model) => [model.model, model]));
    let changed = false;
    for (const model of models) {{
      if (modelNames().includes(model.model) && model.hidden !== false) {{
        model.hidden = false;
        changed = true;
      }}
    }}
    for (const name of modelNames()) {{
      if (!known.has(name)) {{
        models.push(descriptorFor(name));
        changed = true;
        continue;
      }}
      const model = known.get(name);
      if (name === payload.defaultModel && model.isDefault !== true) {{
        model.isDefault = true;
        changed = true;
      }}
    }}
    return changed;
  }};
  const patchModelListResult = (result) => {{
    if (result == null) return false;
    let changed = false;
    if (Array.isArray(result) && patchModelArray(result, true)) changed = true;
    if (Array.isArray(result?.data) && patchModelArray(result.data, true)) changed = true;
    if (Array.isArray(result?.models) && patchModelArray(result.models, true)) changed = true;
    if (Array.isArray(result?.result) && patchModelArray(result.result, true)) changed = true;
    if (Array.isArray(result?.result?.data) && patchModelArray(result.result.data, true)) changed = true;
    if (Array.isArray(result?.result?.models) && patchModelArray(result.result.models, true)) changed = true;
    if (Array.isArray(result?.pages?.[0]?.data) && patchModelArray(result.pages[0].data, true)) changed = true;
    if (Array.isArray(result?.message?.result?.data) && patchModelArray(result.message.result.data, true)) changed = true;
    if (Array.isArray(result?.message?.result?.models) && patchModelArray(result.message.result.models, true)) changed = true;
    return changed;
  }};
  const patchResponse = (data) => {{
    if (data?.type !== "mcp-response") return false;
    const message = data.message || data.response;
    if (!message || message.error) return false;
    return patchModelListResult(message.result);
  }};

  // VS Code Codex 的模型候选在 webview 内还有一层白名单：它读取 Statsig 动态配置
  // 107580212 里的 available_models / use_hidden_models / default_model。若
  // use_hidden_models 为 true，只有 available_models 里的模型会显示，即使下面的
  // hidden:false 已生效。这里必须同时放开这层门，否则自定义模型仍会被前端过滤掉。
  const patchStatsigConfig = (config) => {{
    const value = config?.value;
    if (!value || typeof value !== "object") return config;
    const available = Array.isArray(value.available_models) ? [...value.available_models] : [];
    let changed = false;
    for (const name of modelNames()) {{
      if (!available.includes(name)) {{
        available.push(name);
        changed = true;
      }}
    }}
    const nextValue = {{
      ...value,
      available_models: available,
      use_hidden_models: false,
      default_model: (modelNames().length ? modelNames()[0] : undefined) ?? value.default_model,
    }};
    if (changed || nextValue.use_hidden_models !== false || nextValue.default_model !== value.default_model) {{
      try {{
        config.value = nextValue;
      }} catch {{
        return {{ ...config, value: nextValue }};
      }}
    }}
    return config;
  }};
  const statsigClients = () => {{
    const root = window.__STATSIG__ || globalThis.__STATSIG__;
    if (!root || typeof root !== "object") return [];
    const clients = [root.firstInstance, typeof root.instance === "function" ? root.instance() : null];
    if (root.instances && typeof root.instances === "object") {{
      clients.push(...Object.values(root.instances));
    }}
    return clients.filter((client, index, array) =>
      client && typeof client === "object" && array.indexOf(client) === index,
    );
  }};
  const patchStatsig = () => {{
    for (const client of statsigClients()) {{
      if (typeof client.getDynamicConfig !== "function") continue;
      if (!client.__ccSwitchModelWhitelistPatched) {{
        const original = client.getDynamicConfig.bind(client);
        client.getDynamicConfig = (name, options) => patchStatsigConfig(original(name, options));
        client.__ccSwitchModelWhitelistPatched = true;
      }}
      try {{
        patchStatsigConfig(client.getDynamicConfig("107580212", {{ disableExposureLog: true }}));
      }} catch {{}}
    }}
  }};

  // VSCode 扩展主进程会对大于约 4MB 的消息做 codex-host-chunked-message-v1 分片。
  // model/list 每个条目都携带大段系统提示词，几乎总是超过该阈值，因此必须在这里
  // 自己重组 start/chunk/end 流，等 end 帧完成后再改写 message.result。
  class ChunkAssembler {{
    stack = [];
    root = undefined;
    rootSet = false;
    stringChunks = null;
    stringTarget = null;

    setKey(key) {{
      const top = this.stack[this.stack.length - 1];
      if (!top || top.type !== "object" || top.key != null) {{
        throw new Error("chunked message key was outside an object");
      }}
      top.key = key;
    }}

    saveValue(value) {{
      const top = this.stack[this.stack.length - 1];
      if (!top) {{
        if (this.rootSet) throw new Error("chunked message contained multiple root values");
        this.root = value;
        this.rootSet = true;
        return;
      }}
      if (top.type === "array") {{
        top.value.push(value);
        return;
      }}
      if (top.key == null) throw new Error("chunked message object value had no key");
      Object.defineProperty(top.value, top.key, {{
        configurable: true,
        enumerable: true,
        value,
        writable: true,
      }});
      top.key = null;
    }}

    consume(tokens) {{
      for (const token of tokens) {{
        switch (token.type) {{
          case "array-start": {{
            const value = [];
            this.saveValue(value);
            this.stack.push({{ type: "array", value }});
            break;
          }}
          case "object-start": {{
            const value = {{}};
            this.saveValue(value);
            this.stack.push({{ type: "object", value, key: null }});
            break;
          }}
          case "container-end": {{
            if (!this.stack.pop()) throw new Error("chunked message had an unmatched container end");
            break;
          }}
          case "key": {{
            this.setKey(token.value);
            break;
          }}
          case "value": {{
            this.saveValue(token.value);
            break;
          }}
          case "string-start": {{
            if (this.stringChunks != null) throw new Error("chunked message had nested string chunks");
            this.stringChunks = [];
            this.stringTarget = token.target;
            break;
          }}
          case "string-chunk": {{
            if (this.stringChunks == null) throw new Error("chunked message string chunk had no start");
            this.stringChunks.push(token.value);
            break;
          }}
          case "string-end": {{
            if (this.stringChunks == null || this.stringTarget == null) {{
              throw new Error("chunked message string end had no start");
            }}
            const value = this.stringChunks.join("");
            this.stringChunks = null;
            const target = this.stringTarget;
            this.stringTarget = null;
            if (target === "key") this.setKey(value);
            else this.saveValue(value);
            break;
          }}
        }}
      }}
    }}

    finish() {{
      if (!this.rootSet || this.stack.length > 0 || this.stringChunks != null) {{
        throw new Error("chunked message ended before its value was complete");
      }}
      return this.root;
    }}
  }}

  const chunkAssemblers = new Map();
  const handleHostMessage = (data) => {{
    if (data?.marker !== "codex-host-chunked-message-v1") {{
      patchResponse(data);
      return;
    }}

    if (data.kind === "start") {{
      chunkAssemblers.set(data.transferId, new ChunkAssembler());
      return;
    }}

    const assembler = chunkAssemblers.get(data.transferId);
    if (!assembler) return;
    if (data.kind === "chunk") {{
      assembler.consume(data.tokens || []);
      return;
    }}
    if (data.kind === "end") {{
      chunkAssemblers.delete(data.transferId);
      const message = assembler.finish();
      state.lastMessage = message;
      patchResponse(message);
    }}
  }};

  window.addEventListener(
    "message",
    (event) => {{
      try {{
        handleHostMessage(event?.data);
      }} catch (error) {{
        state.errors.push(String(error?.stack || error?.message || error));
      }}
    }},
    true,
  );

  patchStatsig();
  if (!state.statsigInterval && typeof setInterval === "function") {{
    state.statsigInterval = setInterval(patchStatsig, 1500);
  }}
}})()
"#
    )
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VscodeCodexModelPickerPatchOutcome {
    pub extension_count: usize,
    pub patched_count: usize,
    pub refreshed_count: usize,
    pub model_count: usize,
    pub model_names: Vec<String>,
    pub extensions: Vec<VscodeCodexExtensionPatchStatus>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VscodeCodexExtensionPatchStatus {
    pub extension_dir: String,
    pub index_html_path: String,
    pub script_path: String,
    pub applied: bool,
    pub script_present: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VscodeCodexPatchStatus {
    pub extensions: Vec<VscodeCodexExtensionPatchStatus>,
}

/// Returns VS Code extension roots, with Insiders first because it is the most
/// common target when Code, Code - Insiders and VSCodium coexist.
pub fn vscode_extension_roots() -> Vec<PathBuf> {
    let home = crate::config::get_home_dir();
    let mut roots = vec![
        home.join(".vscode-insiders").join("extensions"),
        home.join(".vscode").join("extensions"),
        home.join(".vscodium").join("extensions"),
        home.join(".vscode-oss").join("extensions"),
    ];
    roots.sort_by_key(|path| !path.starts_with(home.join(".vscode-insiders")));
    roots
}

/// Discovers every installed OpenAI Codex extension whose webview entrypoint
/// can be patched. Missing directories are ignored.
pub fn discover_vscode_codex_extensions() -> Vec<PathBuf> {
    discover_vscode_codex_extensions_in_roots(&vscode_extension_roots())
}

fn discover_vscode_codex_extensions_in_roots(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut discovered = Vec::new();

    for root in roots {
        let Ok(entries) = fs::read_dir(&root) else {
            continue;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if !(name.starts_with("openai.chatgpt-") || name.starts_with("openai.codex-")) {
                continue;
            }
            if path.join("webview").join("index.html").is_file() {
                discovered.push(path);
            }
        }
    }

    discovered.sort();
    discovered.dedup();
    discovered
}

pub fn apply_vscode_codex_model_picker_patch() -> Result<VscodeCodexModelPickerPatchOutcome, String>
{
    let catalog = crate::codex_desktop::load_cc_switch_model_catalog_projection()
        .unwrap_or_else(|_| CodexModelCatalogProjection::empty());
    let script = build_vscode_model_picker_patch_script(&catalog);
    let extensions = discover_vscode_codex_extensions();
    let model_names = catalog.model_names.clone();
    let mut statuses = Vec::new();
    let mut patched_count = 0usize;
    let mut refreshed_count = 0usize;

    for extension_dir in &extensions {
        let index_path = extension_dir.join("webview").join("index.html");
        let script_path = extension_dir
            .join("webview")
            .join("assets")
            .join(PATCH_SCRIPT_FILENAME);

        let prior_status = extension_patch_status(extension_dir);
        crate::config::write_text_file(&script_path, &script).map_err(|error| {
            format!(
                "写入 VSCode Codex 模型补丁失败 {}: {error}",
                script_path.display()
            )
        })?;

        let content = fs::read_to_string(&index_path).map_err(|error| {
            format!(
                "读取 VSCode Codex index.html 失败 {}: {error}",
                index_path.display()
            )
        })?;
        let next = inject_injection_block(&content);
        if next != content {
            crate::config::write_text_file(&index_path, &next).map_err(|error| {
                format!(
                    "写入 VSCode Codex index.html 失败 {}: {error}",
                    index_path.display()
                )
            })?;
            patched_count += 1;
        } else if prior_status.applied {
            refreshed_count += 1;
        }

        statuses.push(extension_patch_status(extension_dir));
    }

    let applied_count = statuses.iter().filter(|status| status.applied).count();
    Ok(VscodeCodexModelPickerPatchOutcome {
        extension_count: extensions.len(),
        patched_count,
        refreshed_count,
        model_count: model_names.len(),
        model_names,
        extensions: statuses,
        message: if applied_count == 0 {
            "未找到可注入的 VSCode Codex 扩展；重载 VS Code 后模型候选才会刷新。".to_string()
        } else {
            format!(
                "已更新 {applied_count} 个 VSCode Codex 扩展；重载 VS Code 后模型候选会显示当前目录。"
            )
        },
    })
}

pub fn remove_vscode_codex_model_picker_patch() -> Result<VscodeCodexPatchStatus, String> {
    let mut statuses = Vec::new();

    for extension_dir in discover_vscode_codex_extensions() {
        let index_path = extension_dir.join("webview").join("index.html");
        let script_path = extension_dir
            .join("webview")
            .join("assets")
            .join(PATCH_SCRIPT_FILENAME);

        if let Ok(content) = fs::read_to_string(&index_path) {
            let next = remove_injection_block(&content);
            if next != content {
                crate::config::write_text_file(&index_path, &next).map_err(|error| {
                    format!(
                        "恢复 VSCode Codex index.html 失败 {}: {error}",
                        index_path.display()
                    )
                })?;
            }
        }
        if script_path.exists() {
            fs::remove_file(&script_path).map_err(|error| {
                format!(
                    "删除 VSCode Codex 模型补丁失败 {}: {error}",
                    script_path.display()
                )
            })?;
        }

        statuses.push(extension_patch_status(&extension_dir));
    }

    Ok(VscodeCodexPatchStatus {
        extensions: statuses,
    })
}

pub fn get_vscode_codex_model_picker_status() -> VscodeCodexPatchStatus {
    VscodeCodexPatchStatus {
        extensions: discover_vscode_codex_extensions()
            .iter()
            .map(|path| extension_patch_status(path))
            .collect(),
    }
}

fn extension_patch_status(extension_dir: &Path) -> VscodeCodexExtensionPatchStatus {
    let index_html_path = extension_dir.join("webview").join("index.html");
    let script_path = extension_dir
        .join("webview")
        .join("assets")
        .join(PATCH_SCRIPT_FILENAME);
    let applied = fs::read_to_string(&index_html_path)
        .map(|content| content.contains(INJECTION_MARKER))
        .unwrap_or(false);
    VscodeCodexExtensionPatchStatus {
        extension_dir: extension_dir.display().to_string(),
        index_html_path: index_html_path.display().to_string(),
        script_path: script_path.display().to_string(),
        applied,
        script_present: script_path.exists(),
    }
}

fn inject_injection_block(content: &str) -> String {
    if content.contains(INJECTION_MARKER) {
        return content.to_string();
    }

    let block = injection_block();
    if let Some(pos) = content.rfind("</head>") {
        return format!("{}{}{}", &content[..pos], block, &content[pos..]);
    }
    if let Some(pos) = content.find("<body") {
        return format!("{}{}{}", &content[..pos], block, &content[pos..]);
    }
    if let Some(pos) = content.find('>') {
        return format!("{}{}{}", &content[..=pos], block, &content[pos + 1..]);
    }
    format!("{block}{content}")
}

fn remove_injection_block(content: &str) -> String {
    let block = injection_block();
    if content.contains(&block) {
        return content.replacen(&block, "", 1);
    }
    content.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write_index(root: &Path, html: &str) {
        let dir = root.join("openai.chatgpt-99.0.0").join("webview");
        fs::create_dir_all(dir.join("assets")).unwrap();
        fs::write(dir.join("index.html"), html).unwrap();
    }

    #[test]
    fn injection_is_idempotent_near_existing_marker() {
        let root = tempfile::tempdir().unwrap();
        let html = "<!doctype html><html><head></head><body></body></html>";
        write_index(root.path(), html);

        let once = inject_injection_block(html);
        let twice = inject_injection_block(&once);

        assert_eq!(once.matches(INJECTION_MARKER).count(), 1);
        assert_eq!(twice, once);
    }

    #[test]
    fn remove_injection_block_removes_only_managed_script() {
        let root = tempfile::tempdir().unwrap();
        let html = "<!doctype html><html><head></head><body></body></html>";
        write_index(root.path(), html);
        let patched = inject_injection_block(html);
        let restored = remove_injection_block(&patched);

        assert!(!restored.contains(INJECTION_MARKER));
        assert!(!restored.contains(PATCH_SCRIPT_SRC));
        assert_eq!(restored.trim(), html.trim());
    }

    #[test]
    fn discovery_ignores_non_codex_extensions_and_missing_webview() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(
            root.path()
                .join("openai.chatgpt-99.0.0")
                .join("webview")
                .join("assets"),
        )
        .unwrap();
        fs::write(
            root.path()
                .join("openai.chatgpt-99.0.0")
                .join("webview")
                .join("index.html"),
            "<html></html>",
        )
        .unwrap();
        fs::create_dir_all(root.path().join("openai.chatgpt-99.0.0-missing")).unwrap();
        fs::create_dir_all(root.path().join("some.other-extension").join("webview")).unwrap();
        fs::write(
            root.path()
                .join("some.other-extension")
                .join("webview")
                .join("index.html"),
            "<html></html>",
        )
        .unwrap();

        let discovered = discover_vscode_codex_extensions_in_roots(&[root.path().to_path_buf()]);
        assert_eq!(discovered.len(), 1);
        assert!(discovered[0].ends_with("openai.chatgpt-99.0.0"));
    }

    #[test]
    fn vscode_model_picker_script_patches_untracked_mcp_response() {
        let catalog = CodexModelCatalogProjection {
            default_model: Some("deepseek-v4-pro".to_string()),
            model_names: vec!["deepseek-v4-pro".to_string(), "gpt-5.6-sol".to_string()],
            models: vec![
                serde_json::json!({
                    "model": "deepseek-v4-pro",
                    "hidden": false,
                    "displayName": "DeepSeek V4 Pro"
                }),
                serde_json::json!({
                    "model": "gpt-5.6-sol",
                    "hidden": false,
                    "displayName": "GPT-5.6-Sol"
                }),
            ],
        };
        let patch_script = build_vscode_model_picker_patch_script(&catalog);
        let eval_script = format!(
            r#"
let window = {{
  addEventListener(type, handler) {{
    if (type === "message") this.handler = handler;
  }},
}};
{patch_script}
const eventData = {{
  type: "mcp-response",
  hostId: "local",
  message: {{
    id: "model-list-1",
    result: {{
      data: [{{ model: "gpt-5.6-sol", hidden: true }}],
    }},
  }},
}};
window.handler({{ data: eventData }});
JSON.stringify(eventData.message.result.data);
"#
        );

        let runtime = rquickjs::Runtime::new().expect("create JavaScript runtime");
        let context = rquickjs::Context::full(&runtime).expect("create JavaScript context");
        let result = context.with(|ctx| {
            let json_text: String = ctx
                .eval(eval_script)
                .expect("execute VSCode model picker patch");
            serde_json::from_str::<serde_json::Value>(&json_text)
                .expect("parse VSCode model picker patch result")
        });

        assert_eq!(
            result
                .as_array()
                .and_then(|models| models
                    .iter()
                    .find(|model| model["model"] == "deepseek-v4-pro"))
                .and_then(|model| model.get("isDefault")),
            Some(&serde_json::Value::Bool(true))
        );
        assert!(result
            .as_array()
            .expect("patched model list")
            .iter()
            .all(|model| model["hidden"] == false));
    }

    #[test]
    fn vscode_model_picker_script_reassembles_chunked_mcp_response() {
        let catalog = CodexModelCatalogProjection {
            default_model: Some("deepseek-v4-pro".to_string()),
            model_names: vec!["deepseek-v4-pro".to_string(), "gpt-5.6-sol".to_string()],
            models: vec![
                serde_json::json!({
                    "model": "deepseek-v4-pro",
                    "hidden": false,
                    "displayName": "DeepSeek V4 Pro"
                }),
                serde_json::json!({
                    "model": "gpt-5.6-sol",
                    "hidden": false,
                    "displayName": "GPT-5.6-Sol"
                }),
            ],
        };
        let patch_script = build_vscode_model_picker_patch_script(&catalog);
        let eval_script = format!(
            r#"
let window = {{
  addEventListener(type, handler) {{
    if (type === "message") this.handler = handler;
  }},
}};
{patch_script}
const tokens = [
  {{ type: "object-start" }},
  {{ type: "key", value: "type" }},
  {{ type: "value", value: "mcp-response" }},
  {{ type: "key", value: "message" }},
  {{ type: "object-start" }},
  {{ type: "key", value: "id" }},
  {{ type: "value", value: "model-list-1" }},
  {{ type: "key", value: "result" }},
  {{ type: "object-start" }},
  {{ type: "key", value: "data" }},
  {{ type: "array-start" }},
  {{ type: "object-start" }},
  {{ type: "key", value: "model" }},
  {{ type: "value", value: "gpt-5.6-sol" }},
  {{ type: "key", value: "hidden" }},
  {{ type: "value", value: true }},
  {{ type: "container-end" }},
  {{ type: "container-end" }},
  {{ type: "container-end" }},
  {{ type: "container-end" }},
  {{ type: "container-end" }},
];
window.handler({{ data: {{
  marker: "codex-host-chunked-message-v1",
  kind: "start",
  transferId: "t-model-list",
  sequence: 0,
}} }});
window.handler({{ data: {{
  marker: "codex-host-chunked-message-v1",
  kind: "chunk",
  transferId: "t-model-list",
  sequence: 1,
  tokens,
}} }});
window.handler({{ data: {{
  marker: "codex-host-chunked-message-v1",
  kind: "end",
  transferId: "t-model-list",
  sequence: 2,
}} }});
JSON.stringify(window.__ccSwitchVscodeCodexModelPickerV1.lastMessage.message.result.data);
"#
        );

        let runtime = rquickjs::Runtime::new().expect("create JavaScript runtime");
        let context = rquickjs::Context::full(&runtime).expect("create JavaScript context");
        let result = context.with(|ctx| {
            let json_text: String = ctx
                .eval(eval_script)
                .expect("execute chunked VSCode model picker patch");
            serde_json::from_str::<serde_json::Value>(&json_text)
                .expect("parse chunked VSCode model picker patch result")
        });

        let models = result.as_array().expect("patched model list");
        assert!(
            models
                .iter()
                .any(|model| model["model"] == "deepseek-v4-pro"),
            "custom model should be injected"
        );
        assert!(models.iter().all(|model| model["hidden"] == false));
    }

    #[test]
    fn vscode_model_picker_script_unlocks_statsig_model_gate() {
        let catalog = CodexModelCatalogProjection {
            default_model: Some("deepseek-v4-pro".to_string()),
            model_names: vec!["deepseek-v4-pro".to_string(), "gpt-5.6-sol".to_string()],
            models: vec![serde_json::json!({
                "model": "deepseek-v4-pro",
                "hidden": false,
            })],
        };
        let patch_script = build_vscode_model_picker_patch_script(&catalog);
        let eval_script = format!(
            r#"
let config = {{
  value: {{
    available_models: ["gpt-5.6-sol"],
    use_hidden_models: true,
    default_model: "gpt-5.6-sol",
  }},
}};
const statsig = {{
  firstInstance: {{
    getDynamicConfig(name) {{
      if (name === "107580212") return config;
      return null;
    }},
  }},
  instance() {{ return null; }},
}};
let window = {{
  __STATSIG__: statsig,
  addEventListener() {{}},
  setInterval() {{}},
}};
{patch_script}
JSON.stringify({{
  use_hidden_models: config.value.use_hidden_models,
  available_models: config.value.available_models,
  default_model: config.value.default_model,
}});
"#
        );

        let runtime = rquickjs::Runtime::new().expect("create JavaScript runtime");
        let context = rquickjs::Context::full(&runtime).expect("create JavaScript context");
        let result = context.with(|ctx| {
            let json_text: String = ctx
                .eval(eval_script)
                .expect("execute VSCode Statsig model gate patch");
            serde_json::from_str::<serde_json::Value>(&json_text)
                .expect("parse VSCode Statsig model gate patch result")
        });

        assert_eq!(result["use_hidden_models"], serde_json::Value::Bool(false));
        assert!(result["available_models"]
            .as_array()
            .expect("available_models is an array")
            .iter()
            .any(|name| name == "deepseek-v4-pro"));
        assert_eq!(
            result["default_model"],
            serde_json::Value::String("deepseek-v4-pro".to_string())
        );
    }
}
