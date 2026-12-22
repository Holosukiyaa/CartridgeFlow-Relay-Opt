//! 作者设计台主控制器：全功能原生 GPUI 重写（对等并超越 WebView 版全部 60+ op 与交互能力）。
//! 严禁出现 macOS 左上角三点；支持浅色/深色双主题、无损预设保存、真实框选批注、双图对比/洋葱皮、
//! 人工接力上传与 Downloads 扫描、共享媒体仓/数据仓/文档仓全量管理、运行态镜像控制及完整 ACP AI 代理协同。

pub mod agent_and_modals;
pub mod metro_rail;
pub mod state;
pub mod trial_stage;

use crate::bridge::{AuthorBridge, check_ok_payload};
use crate::contract::{
    MetroStepNode, SharedSlotArc, UiPreferences, build_metro_topology, parse_keyword_tags,
};
use crate::runtime_app::state::open_file_in_os;
use crate::theme::{CfPalette, CfThemeVariant, MONO_FONT, SANS_FONT, apply_cf_theme, c, palette};
use crate::ui_kit::btn_mono;
use crate::widgets::{encode_base64, icon_label, lucide_icon};
use gpui_kit::component::StyledExt;
use gpui_kit::component::input::{EditorState, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext, ClipboardItem, Context, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, PathPromptOptions, Render, ScrollHandle,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use serde_json::{Map, Value, json};
use state::*;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::time::Duration;

/// 无损合并预设 `steps` 与 `inputs`：
/// 仅增量更新 `pause_after` / `gate.enabled`，绝不清空已有步骤策略中的
/// `enabled`（旁路跳过）、`mode`、`disabled_substeps`、`guidance`、`rules`、`params`、`gate.note` 等字段。
pub fn merge_preset_steps_preserving_strategy(
    existing: &Value,
    effective_inputs: &Map<String, Value>,
    pause_steps: &HashSet<String>,
) -> Value {
    let mut preset_obj = if existing.is_object() {
        existing.clone()
    } else {
        json!({"id": "default", "name": "当前预设"})
    };
    let mut steps_map = preset_obj
        .get("steps")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    // 1. 保留现有步骤的所有策略字段，同步 gate / pause_after 开关
    for (sid, s_val) in steps_map.iter_mut() {
        if !s_val.is_object() {
            *s_val = json!({});
        }
        let Some(sobj) = s_val.as_object_mut() else {
            continue;
        };
        if pause_steps.contains(sid) {
            sobj.insert("pause_after".to_owned(), json!(true));
            let gate_entry = sobj.entry("gate".to_owned()).or_insert_with(|| json!({}));
            if let Some(gobj) = gate_entry.as_object_mut() {
                gobj.insert("enabled".to_owned(), json!(true));
            }
        } else {
            sobj.remove("pause_after");
            if let Some(gobj) = sobj.get_mut("gate").and_then(Value::as_object_mut) {
                gobj.insert("enabled".to_owned(), json!(false));
                if gobj.len() == 1 {
                    sobj.remove("gate");
                }
            }
        }
    }

    // 2. 对新增开启停顿口但原 steps 中尚无条目的步骤补写停顿口
    for sid in pause_steps {
        if !steps_map.contains_key(sid) {
            steps_map.insert(
                sid.clone(),
                json!({
                    "pause_after": true,
                    "gate": { "enabled": true }
                }),
            );
        }
    }

    // 3. 清理完全空对象步骤，避免污染 presets.json
    steps_map.retain(|_, v| !v.as_object().is_some_and(|m| m.is_empty()));

    preset_obj["inputs"] = Value::Object(effective_inputs.clone());
    preset_obj["steps"] = Value::Object(steps_map);
    preset_obj
}

fn extract_local_media_candidates(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for raw_tok in text.split(|ch: char| {
        ch.is_whitespace() || matches!(ch, '"' | '\'' | '`' | '(' | ')' | '[' | ']' | '<' | '>')
    }) {
        let tok = raw_tok.trim_matches(|c: char| matches!(c, ',' | ';' | '。' | '，'));
        if tok.len() < 6 {
            continue;
        }
        let low = tok.to_ascii_lowercase();
        let is_img = [".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp"]
            .iter()
            .any(|ext| low.ends_with(ext));
        if !is_img {
            continue;
        }
        let looks_path = tok.contains('\\')
            || tok.contains('/')
            || tok.starts_with("file://")
            || (tok.len() > 2 && tok.as_bytes()[1] == b':');
        if looks_path && seen.insert(tok.to_owned()) {
            out.push(tok.to_owned());
        }
    }
    out
}

pub struct AuthorDeskApp {
    pub bridge: AuthorBridge,
    pub focus_handle: FocusHandle,
    pub prefs: UiPreferences,
    pub theme: CfThemeVariant,

    // 卡带、预设与动态拓扑
    pub catalog_cards: Vec<Value>,
    pub selected_card_id: String,
    pub card_json: Value,
    pub xray_json: Option<Value>,
    pub presets: Vec<Value>,
    pub selected_preset_id: String,
    pub dirty_preset: bool,
    pub effective_inputs: Map<String, Value>,
    pub pause_steps: HashSet<String>,
    pub metro_nodes: Vec<MetroStepNode>,
    pub shared_arcs: Vec<SharedSlotArc>,
    pub selected_step_idx: usize,
    pub highlighted_slot_key: Option<String>,

    // 动态 DAG 链路画布平移/缩放/节点拖拽/真实视口自动适配
    pub canvas_tx: f32,
    pub canvas_ty: f32,
    pub canvas_scale: f32,
    pub canvas_serpentine: bool,
    pub canvas_layout_manual: bool,
    pub canvas_viewport_origin: (f32, f32),
    pub canvas_viewport_size: (f32, f32),
    pub canvas_auto_fitted_key: String,
    pub canvas_panning: bool,
    pub canvas_drag_start_mouse: (f32, f32),
    pub canvas_drag_start_offset: (f32, f32),
    pub dragging_node: Option<(usize, f32, f32, f32, f32)>,
    pub node_drag_offsets: HashMap<usize, (f32, f32)>,

    // 单点试跑、对比、洋葱皮、真实框选批注与人工接力
    pub recent_trials: Vec<Value>,
    pub selected_trial: Option<Value>,
    pub compare_trial: Option<Value>,
    pub preview_mode: PreviewMode,
    pub selected_visual_idx: usize,
    pub onion_opacity: f32,
    pub bbox_dragging: bool,
    pub bbox_drag_start: (f32, f32),
    pub bbox_canvas_origin: (f32, f32),
    pub bbox_canvas_size: (f32, f32),
    pub bbox_active_img_dims: Option<(u32, u32)>,
    pub image_dims_cache: RefCell<HashMap<String, Option<(u32, u32)>>>,
    pub bbox_draft: Option<BboxRect>,
    pub pending_annotation_ids: Vec<String>,
    pub trial_running: bool,
    pub relay_state: Option<Value>,
    pub relay_downloads: Vec<Value>,
    pub validate_report: Option<Value>,
    pub deploy_report: Option<Value>,

    // 底部试跑台与实时运行日志
    pub dock_tab: AuthorDockTab,
    pub logs: Vec<AuthorLogEntry>,
    pub log_filter: AuthorLogFilter,
    pub log_only_selected_step: bool,
    pub slots_only_selected_step: bool,
    pub inspector_advanced_slot_open: bool,
    pub inspector_source_tab: bool,
    pub trial_history_menu_open: bool,
    pub step_menu_open: bool,
    pub switcher_card_id: String,
    pub switcher_preset_id: String,
    pub dock_logs_follow: bool,
    pub agent_actions_open: bool,
    pub preset_diff_inspect_id: Option<String>,
    pub open_enum_slot: Option<String>,
    pub canvas_open_slot_menu: Option<(usize, String)>,
    pub dock_expanded_large: bool,
    pub selected_datastore_row: usize,
    pub trial_result_view_tab: usize,

    // 全局拾取模式 & 弹窗 & Toast 自动消失
    pub picker_mode: bool,
    pub picked_context: Option<(String, Value)>,
    pub active_modal: AuthorModal,
    pub toast_msg: Option<String>,
    pub toast_seq: u64,
    pub error_msg: Option<String>,

    // 外挂仓弹窗与设置页数据缓存
    pub docs_vault_files: Vec<Value>,
    pub docs_vault_content: Option<(String, String)>,
    pub docs_raw_mode: bool,
    pub datastore_rows: Vec<Value>,
    pub ds_sources_tab: bool,
    pub ds_sources_cache: String,
    pub ds_sources_vault_id: String,
    pub ds_sources_dirty_sync: bool,
    pub media_vault_items: Vec<Value>,
    pub media_cat_filter: String,
    pub media_locked_only: bool,
    pub runtime_mirror_instances: Vec<Value>,
    pub settings_tab: AuthorSettingsTab,

    // ACP AI 代理
    pub agent_tab: AgentPaneTab,
    pub agent_drivers: Vec<Value>,
    pub agent_sessions: Vec<Value>,
    pub active_session_id: Option<String>,
    pub active_driver_id: String,
    pub agent_messages: Vec<Value>,
    pub agent_checkpoints: Vec<Value>,
    pub agent_commands: Vec<Value>,
    pub agent_bridge_status: Option<Value>,
    pub agent_session_meta: Option<Value>,
    pub agent_terminal_spec: Option<Value>,
    pub agent_checkpoints_open: bool,
    pub agent_slash_open: bool,
    pub agent_driver_menu_open: bool,
    pub agent_model_menu_open: bool,
    pub agent_fullscreen: bool,
    pub agent_scroll: ScrollHandle,
    pub agent_status_text: String,
    pub agent_live_thinking: String,
    pub agent_live_tools: Vec<(String, String)>,
    pub agent_pending_perm: Option<Value>,
    pub agent_streaming: bool,
    pub agent_perm_mode: String,
    pub pending_attachments: Vec<Value>,
    pub resolved_chat_media: HashMap<String, String>,

    // 原生输入实体
    pub new_kw_input: Entity<InputState>,
    pub kw_inputs: BTreeMap<String, Entity<InputState>>,
    pub annotation_input: Entity<InputState>,
    pub cmd_search_input: Entity<InputState>,
    pub agent_prompt_input: Entity<InputState>,
    pub ds_search_input: Entity<InputState>,
    pub ds_sources_editor: Entity<EditorState>,
    pub slot_upsert_id_input: Entity<InputState>,
    pub slot_upsert_item_input: Entity<InputState>,
    pub slot_upsert_editor: Entity<EditorState>,
    pub docs_search_input: Entity<InputState>,
    pub new_card_title_input: Entity<InputState>,
    pub new_card_goal_input: Entity<InputState>,
    pub new_preset_name_input: Entity<InputState>,
    pub custom_drv_cmd_input: Entity<InputState>,
    pub custom_drv_args_input: Entity<InputState>,
    pub slot_inputs: BTreeMap<String, Entity<InputState>>,
}

impl Focusable for AuthorDeskApp {
    fn focus_handle(&self, _cx: &gpui_kit::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl AuthorDeskApp {
    pub fn new(bridge: AuthorBridge, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let prefs = UiPreferences::load_from(&UiPreferences::default_path());
        let theme = CfThemeVariant::from_str(&prefs.theme);

        let new_kw_input = cx.new(|cx| InputState::new(window, cx).placeholder("+ 添加关键词后点新增"));
        let annotation_input = cx.new(|cx| InputState::new(window, cx).placeholder("框选画面或在下方输入批注反馈（自动绑定当前试跑与选区坐标）…"));
        let cmd_search_input = cx.new(|cx| InputState::new(window, cx).placeholder("搜索步骤、插槽、预设或资产仓…"));
        let agent_prompt_input = cx.new(|cx| InputState::new(window, cx).placeholder("吩咐 AI 代理修改卡带、调排榜规则或敲 / 命令…"));
        let ds_search_input = cx.new(|cx| InputState::new(window, cx).placeholder("搜索数据仓标题或关键词…"));
        let ds_sources_editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("json")
                .placeholder("在此编辑多行信源配置 JSON（sources.json）…")
        });
        let slot_upsert_id_input = cx.new(|cx| InputState::new(window, cx).placeholder("输入 slot_id（如 focus_keywords）"));
        let slot_upsert_item_input = cx.new(|cx| InputState::new(window, cx).placeholder("可选 item_id（留空直接更新整槽）"));
        let slot_upsert_editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("json")
                .placeholder("{\"label\": \"示例\", \"default\": \"\"}")
        });
        let docs_search_input = cx.new(|cx| InputState::new(window, cx).placeholder("筛选仓内文件名或路径…"));
        let new_card_title_input = cx.new(|cx| InputState::new(window, cx).placeholder("如：竞品落地页浅色 UI 逆向厂"));
        let new_card_goal_input = cx.new(|cx| InputState::new(window, cx).placeholder("一句话描述目标产物与核心能力"));
        let new_preset_name_input = cx.new(|cx| InputState::new(window, cx).placeholder("新预设名称，如：浅色大厂官网专拆"));
        let custom_drv_cmd_input = cx.new(|cx| InputState::new(window, cx).placeholder("agy.exe / claude / gemini"));
        let custom_drv_args_input = cx.new(|cx| InputState::new(window, cx).placeholder("acp --stdio"));

        let mut app = Self {
            bridge,
            focus_handle: cx.focus_handle(),
            prefs,
            theme,
            catalog_cards: Vec::new(),
            selected_card_id: String::new(),
            card_json: Value::Null,
            xray_json: None,
            presets: Vec::new(),
            selected_preset_id: String::new(),
            dirty_preset: false,
            effective_inputs: Map::new(),
            pause_steps: HashSet::new(),
            metro_nodes: Vec::new(),
            shared_arcs: Vec::new(),
            selected_step_idx: 0,
            highlighted_slot_key: None,
            canvas_tx: 32.0,
            canvas_ty: 58.0,
            canvas_scale: 0.72,
            canvas_serpentine: true,
            canvas_layout_manual: false,
            canvas_viewport_origin: (0.0, 0.0),
            canvas_viewport_size: (0.0, 0.0),
            canvas_auto_fitted_key: String::new(),
            canvas_panning: false,
            canvas_drag_start_mouse: (0.0, 0.0),
            canvas_drag_start_offset: (0.0, 0.0),
            dragging_node: None,
            node_drag_offsets: HashMap::new(),
            recent_trials: Vec::new(),
            selected_trial: None,
            compare_trial: None,
            preview_mode: PreviewMode::Single,
            selected_visual_idx: 0,
            onion_opacity: 0.5,
            bbox_dragging: false,
            bbox_drag_start: (0.0, 0.0),
            bbox_canvas_origin: (0.0, 0.0),
            bbox_canvas_size: (0.0, 0.0),
            bbox_active_img_dims: None,
            image_dims_cache: RefCell::new(HashMap::new()),
            bbox_draft: None,
            pending_annotation_ids: Vec::new(),
            trial_running: false,
            relay_state: None,
            relay_downloads: Vec::new(),
            validate_report: None,
            deploy_report: None,
            dock_tab: AuthorDockTab::Trial,
            logs: Vec::new(),
            log_filter: AuthorLogFilter::All,
            log_only_selected_step: false,
            slots_only_selected_step: true,
            inspector_advanced_slot_open: false,
            inspector_source_tab: false,
            trial_history_menu_open: false,
            step_menu_open: false,
            switcher_card_id: String::new(),
            switcher_preset_id: String::new(),
            dock_logs_follow: true,
            agent_actions_open: false,
            preset_diff_inspect_id: None,
            open_enum_slot: None,
            canvas_open_slot_menu: None,
            dock_expanded_large: false,
            selected_datastore_row: 0,
            trial_result_view_tab: 0,
            picker_mode: false,
            picked_context: None,
            active_modal: AuthorModal::None,
            toast_msg: None,
            toast_seq: 0,
            error_msg: None,
            docs_vault_files: Vec::new(),
            docs_vault_content: None,
            docs_raw_mode: false,
            datastore_rows: Vec::new(),
            ds_sources_tab: false,
            ds_sources_cache: String::new(),
            ds_sources_vault_id: String::new(),
            ds_sources_dirty_sync: false,
            media_vault_items: Vec::new(),
            media_cat_filter: "all".into(),
            media_locked_only: false,
            runtime_mirror_instances: Vec::new(),
            settings_tab: AuthorSettingsTab::Theme,
            agent_tab: AgentPaneTab::Agent,
            agent_drivers: Vec::new(),
            agent_sessions: Vec::new(),
            active_session_id: None,
            active_driver_id: "cf-builtin".into(),
            agent_messages: Vec::new(),
            agent_checkpoints: Vec::new(),
            agent_commands: Vec::new(),
            agent_bridge_status: None,
            agent_session_meta: None,
            agent_terminal_spec: None,
            agent_checkpoints_open: false,
            agent_slash_open: false,
            agent_driver_menu_open: false,
            agent_model_menu_open: false,
            agent_fullscreen: false,
            agent_scroll: ScrollHandle::new(),
            agent_status_text: "就绪".into(),
            agent_live_thinking: String::new(),
            agent_live_tools: Vec::new(),
            agent_pending_perm: None,
            agent_streaming: false,
            agent_perm_mode: "card_dev".into(),
            pending_attachments: Vec::new(),
            resolved_chat_media: HashMap::new(),
            new_kw_input,
            kw_inputs: BTreeMap::new(),
            annotation_input,
            cmd_search_input,
            agent_prompt_input,
            ds_search_input,
            ds_sources_editor,
            slot_upsert_id_input,
            slot_upsert_item_input,
            slot_upsert_editor,
            docs_search_input,
            new_card_title_input,
            new_card_goal_input,
            new_preset_name_input,
            custom_drv_cmd_input,
            custom_drv_args_input,
            slot_inputs: BTreeMap::new(),
        };

        let ag_in = app.agent_prompt_input.clone();
        cx.subscribe_in(&ag_in, window, |this, _, ev: &InputEvent, window, cx| {
            if matches!(ev, InputEvent::PressEnter { shift: false, .. }) {
                this.send_agent_prompt(None, window, cx);
            }
        })
        .detach();
        let ann_in = app.annotation_input.clone();
        cx.subscribe_in(&ann_in, window, |this, _, ev: &InputEvent, window, cx| {
            if matches!(ev, InputEvent::PressEnter { shift: false, .. }) {
                this.submit_trial_annotation(window, cx);
            }
        })
        .detach();

        app.bootstrap(window, cx);
        app.start_event_streams(cx);
        app
    }

    pub fn current_catalog_card(&self) -> Option<&Value> {
        self.catalog_cards
            .iter()
            .find(|c| c["id"].as_str() == Some(self.selected_card_id.as_str()))
    }

    pub fn current_preset_value(&self) -> Option<&Value> {
        self.presets
            .iter()
            .find(|p| p["id"].as_str() == Some(self.selected_preset_id.as_str()))
    }

    pub fn driver_display_name(&self, driver_id: &str) -> String {
        self.agent_drivers
            .iter()
            .find(|d| d["manifest"]["id"].as_str() == Some(driver_id))
            .and_then(|d| d["manifest"]["name"].as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| driver_id.to_owned())
    }

    pub fn p(&self) -> CfPalette {
        palette(self.theme)
    }

    pub fn save_prefs(&self) {
        let _ = self.prefs.save_to(&UiPreferences::default_path());
    }

    pub fn push_log(
        &mut self,
        step_id: impl Into<String>,
        level: AuthorLogLevel,
        message: impl Into<String>,
    ) {
        self.logs.push(AuthorLogEntry {
            time: now_hms(),
            step_id: step_id.into(),
            level,
            message: message.into(),
        });
        if self.logs.len() > 500 {
            let drop_n = self.logs.len() - 500;
            self.logs.drain(0..drop_n);
        }
    }

    pub fn set_toast(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.toast_seq = self.toast_seq.wrapping_add(1);
        let seq = self.toast_seq;
        self.toast_msg = Some(msg.into());
        self.error_msg = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(4)).await;
            let _ = this.update(cx, |this, cx| {
                if this.toast_seq == seq {
                    this.toast_msg = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn bootstrap(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Ok(cat) = self.bridge.call_blocking(json!({"op": "catalog"})) {
            self.catalog_cards = cat["cards"].as_array().cloned().unwrap_or_default();
        }
        if let Ok(drvs) = self.bridge.call_blocking(json!({"op": "agent_drivers_list"})) {
            self.agent_drivers = drvs["drivers"].as_array().cloned().unwrap_or_default();
            if let Some(rec) = drvs["recommended_driver_id"].as_str().filter(|s| !s.is_empty()) {
                self.active_driver_id = rec.to_owned();
            } else if let Some(first_avail) = self
                .agent_drivers
                .iter()
                .find(|d| d["available"].as_bool() == Some(true))
                .and_then(|d| d["manifest"]["id"].as_str())
            {
                self.active_driver_id = first_avail.to_owned();
            }
        }
        if let Some(first) = self.catalog_cards.first().and_then(|c| c["id"].as_str()) {
            let cid = first.to_owned();
            self.load_card(&cid, window, cx);
        }
    }

    pub fn load_card(&mut self, card_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.selected_card_id = card_id.to_owned();
        self.selected_step_idx = 0;
        self.dirty_preset = false;
        self.selected_trial = None;
        self.compare_trial = None;
        self.bbox_draft = None;
        self.relay_state = None;
        self.relay_downloads.clear();
        self.highlighted_slot_key = None;
        self.open_enum_slot = None;
        self.canvas_open_slot_menu = None;
        self.dock_expanded_large = false;
        self.selected_datastore_row = 0;
        self.trial_result_view_tab = 0;
        self.node_drag_offsets.clear();
        self.canvas_layout_manual = false;
        self.canvas_auto_fitted_key.clear();

        if let Ok(insp) = self.bridge.call_blocking(json!({"op": "inspect", "card_id": card_id})) {
            self.card_json = insp["card"].clone();
        }
        if let Ok(xr) = self.bridge.call_blocking(json!({"op": "author_xray", "card_id": card_id})) {
            self.xray_json = Some(xr);
        }
        if let Ok(pr) = self.bridge.call_blocking(json!({"op": "author_presets_list", "card_id": card_id})) {
            let doc = pr.get("presets_doc").or_else(|| pr.get("doc"));
            self.presets = doc
                .and_then(|d| d["presets"].as_array())
                .or_else(|| pr["presets"].as_array())
                .cloned()
                .unwrap_or_default();
            let default_pid = doc
                .and_then(|d| d["default_preset_id"].as_str())
                .or_else(|| pr["default_preset_id"].as_str());
            if let Some(dp) = default_pid
                .filter(|id| self.presets.iter().any(|p| p["id"].as_str() == Some(*id)))
            {
                self.selected_preset_id = dp.to_owned();
            } else if let Some(first_pid) = self.presets.first().and_then(|p| p["id"].as_str()) {
                self.selected_preset_id = first_pid.to_owned();
            } else {
                self.selected_preset_id.clear();
            }
        }
        self.apply_selected_preset_inputs(window, cx);
        self.rebuild_metro_topology();
        self.fit_canvas_to_content();
        self.refresh_recent_trials(cx);

        self.active_session_id = None;
        self.agent_sessions.clear();
        self.agent_messages.clear();
        self.agent_checkpoints.clear();
        self.agent_checkpoints_open = false;
        self.agent_slash_open = false;
        self.agent_driver_menu_open = false;
        self.agent_model_menu_open = false;
        self.agent_live_thinking.clear();
        self.agent_live_tools.clear();
        self.resolved_chat_media.clear();
        self.refresh_agent_panel(cx);

        self.push_log(
            "system",
            AuthorLogLevel::Info,
            format!(
                "已载入卡带「{}」· {} 个步骤 / {} 套场景预设 / {} 条跨房共享插槽联动",
                self.card_json["title"].as_str().unwrap_or(card_id),
                self.metro_nodes.len(),
                self.presets.len(),
                self.shared_arcs.len()
            ),
        );
        cx.notify();
    }

    // ===== AI 代理会话与斜杠命令完整控制 =====

    pub fn refresh_agent_panel(&mut self, cx: &mut Context<Self>) {
        if self.selected_card_id.is_empty() {
            return;
        }
        let bridge = self.bridge.clone();
        let cid = self.selected_card_id.clone();
        let cur_drv = self.active_driver_id.clone();
        let cur_sid = self.active_session_id.clone();
        cx.spawn(async move |this, cx| {
            let drvs = bridge.call(json!({"op": "agent_drivers_list"})).await.ok();
            let sess = bridge
                .call(json!({"op": "agent_session_list", "card_id": cid}))
                .await
                .ok();
            let ckpts = bridge
                .call(json!({"op": "agent_checkpoint_list", "card_id": cid}))
                .await
                .ok();
            let status = bridge
                .call(json!({"op": "author_agent_status", "card_id": cid}))
                .await
                .ok();

            let resolved_sid = cur_sid.or_else(|| {
                sess.as_ref()
                    .and_then(|s| s["active_session_id"].as_str())
                    .map(str::to_owned)
            });
            let resolved_drv = sess
                .as_ref()
                .and_then(|s| s["sessions"].as_array())
                .and_then(|arr| {
                    resolved_sid.as_deref().and_then(|sid| {
                        arr.iter()
                            .find(|x| x["session_id"].as_str() == Some(sid))
                            .and_then(|x| x["driver_id"].as_str())
                            .map(str::to_owned)
                    })
                })
                .or_else(|| {
                    drvs.as_ref()
                        .and_then(|d| d["recommended_driver_id"].as_str())
                        .map(str::to_owned)
                })
                .unwrap_or(cur_drv);

            let cmds = bridge
                .call(json!({
                    "op": "agent_commands_list",
                    "driver_id": resolved_drv,
                    "session_id": resolved_sid,
                }))
                .await
                .ok();

            let _ = this.update(cx, |this, cx| {
                if this.selected_card_id != cid {
                    return;
                }
                if let Some(d) = drvs {
                    this.agent_drivers = d["drivers"].as_array().cloned().unwrap_or_default();
                }
                if let Some(st) = status {
                    this.agent_bridge_status = Some(st);
                }
                if let Some(s) = sess {
                    this.agent_sessions = s["sessions"].as_array().cloned().unwrap_or_default();
                    let active_sid = s["active_session_id"]
                        .as_str()
                        .map(str::to_owned)
                        .or_else(|| {
                            this.agent_sessions
                                .first()
                                .and_then(|x| x["session_id"].as_str())
                                .map(str::to_owned)
                        });
                    if this.active_session_id.is_none() || this.agent_messages.is_empty() {
                        this.active_session_id = active_sid;
                        this.agent_messages = s["messages"].as_array().cloned().unwrap_or_default();
                        this.resolve_chat_media_paths(cx);
                    }
                    if let Some(ref sid) = this.active_session_id {
                        if let Some(rec) = this
                            .agent_sessions
                            .iter()
                            .find(|x| x["session_id"].as_str() == Some(sid.as_str()))
                        {
                            if let Some(d_id) = rec["driver_id"].as_str().filter(|v| !v.is_empty()) {
                                this.active_driver_id = d_id.to_owned();
                            }
                            if let Some(pm) =
                                rec["permission_profile"].as_str().filter(|v| !v.is_empty())
                            {
                                this.agent_perm_mode = pm.to_owned();
                            }
                            if let Some(st) = rec["status"].as_str() {
                                this.agent_status_text = match st {
                                    "ready" => "已就绪".into(),
                                    "starting" => "连接中".into(),
                                    "error" => "连接异常".into(),
                                    "stopped" => "已停止（可续接）".into(),
                                    "disconnected" => "已断开（点重连续接）".into(),
                                    other => other.to_owned(),
                                };
                            }
                        }
                    } else {
                        this.active_driver_id = resolved_drv.clone();
                        this.agent_status_text = "就绪（发送首条消息自动建会话）".into();
                    }
                }
                if let Some(c) = ckpts {
                    this.agent_checkpoints =
                        c["checkpoints"].as_array().cloned().unwrap_or_default();
                }
                if let Some(cm) = cmds {
                    let mut merged_cmds = Vec::new();
                    if let Some(hc) = cm["host_commands"].as_array() {
                        merged_cmds.extend(hc.iter().cloned());
                    }
                    if let Some(ac) = cm["agent_commands"].as_array() {
                        merged_cmds.extend(ac.iter().cloned());
                    }
                    if merged_cmds.is_empty() {
                        if let Some(old) = cm["commands"].as_array() {
                            merged_cmds.extend(old.iter().cloned());
                        }
                    }
                    this.agent_commands = merged_cmds;
                    if cm.get("session_meta").is_some_and(|v| v.is_object()) {
                        this.agent_session_meta = Some(cm["session_meta"].clone());
                    }
                }
                this.agent_scroll.scroll_to_bottom();
                cx.notify();
            });
        })
        .detach();
    }

    pub fn resolve_chat_media_paths(&mut self, cx: &mut Context<Self>) {
        let mut candidates = Vec::new();
        for m in &self.agent_messages {
            if let Some(txt) = m["text"].as_str() {
                for p in extract_local_media_candidates(txt) {
                    if !self.resolved_chat_media.contains_key(&p) && !candidates.contains(&p) {
                        candidates.push(p);
                    }
                }
            }
        }
        if candidates.is_empty() {
            return;
        }
        let bridge = self.bridge.clone();
        let cid = self.selected_card_id.clone();
        cx.spawn(async move |this, cx| {
            if let Ok(v) = bridge
                .call(json!({
                    "op": "author_resolve_local_media",
                    "card_id": cid,
                    "paths": candidates,
                }))
                .await
            {
                let _ = this.update(cx, |this, cx| {
                    let mut updated = false;
                    if let Some(arr) = v["items"].as_array() {
                        for it in arr {
                            if it["ok"].as_bool() == Some(true) {
                                if let (Some(raw), Some(abs)) =
                                    (it["raw"].as_str(), it["path"].as_str())
                                {
                                    this.resolved_chat_media
                                        .insert(raw.to_owned(), abs.to_owned());
                                    updated = true;
                                }
                            }
                        }
                    } else if let Some(map) = v["resolved"].as_object() {
                        for (raw, info) in map {
                            if let Some(abs) = info["path"]
                                .as_str()
                                .or_else(|| info.as_str())
                            {
                                this.resolved_chat_media
                                    .insert(raw.clone(), abs.to_owned());
                                updated = true;
                            }
                        }
                    }
                    if updated {
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub fn select_agent_session(&mut self, session_id: String, cx: &mut Context<Self>) {
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "agent_session_read",
                    "session_id": session_id,
                    "limit": 120,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("切换会话失败: {err}"));
                        } else {
                            this.active_session_id = Some(session_id.clone());
                            this.agent_messages =
                                v["messages"].as_array().cloned().unwrap_or_default();
                            if let Some(d_id) =
                                v["session"]["driver_id"].as_str().filter(|s| !s.is_empty())
                            {
                                this.active_driver_id = d_id.to_owned();
                            }
                            if let Some(pm) = v["session"]["permission_profile"]
                                .as_str()
                                .filter(|s| !s.is_empty())
                            {
                                this.agent_perm_mode = pm.to_owned();
                            }
                            this.agent_status_text = match v["session"]["status"].as_str() {
                                Some("disconnected") => "已断开（点重连续接）".into(),
                                Some("stopped") => "已停止（可续接）".into(),
                                _ => "已就绪".into(),
                            };
                            this.error_msg = None;
                            this.resolve_chat_media_paths(cx);
                            this.agent_scroll.scroll_to_bottom();
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("读取会话失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn resume_agent_session(
        &mut self,
        session_id: String,
        silent: bool,
        cx: &mut Context<Self>,
    ) {
        let cid = self.selected_card_id.clone();
        let step_id = self.metro_nodes.get(self.selected_step_idx).map(|n| n.id.clone());
        let bridge = self.bridge.clone();
        self.agent_status_text = "正在断点续接…".into();
        self.agent_streaming = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "agent_session_resume",
                    "session_id": session_id,
                    "card_id": cid,
                    "active_step_id": step_id,
                    "silent": silent,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.agent_streaming = false;
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("断点续接失败: {err}"));
                            this.agent_status_text = "续接失败".into();
                        } else {
                            this.active_session_id = Some(session_id);
                            if let Some(msgs) = v["messages"].as_array() {
                                this.agent_messages = msgs.clone();
                            }
                            if v.get("session_meta").is_some_and(|x| x.is_object()) {
                                this.agent_session_meta = Some(v["session_meta"].clone());
                            }
                            this.agent_status_text = "已就绪".into();
                            if !silent {
                                this.set_toast("已断点续接原 AI 代理会话", cx);
                            }
                            this.resolve_chat_media_paths(cx);
                            this.agent_scroll.scroll_to_bottom();
                            this.refresh_agent_panel(cx);
                        }
                    }
                    Err(e) => {
                        this.error_msg = Some(format!("断点续接失败: {e}"));
                        this.agent_status_text = "续接失败".into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn stop_agent_session(&mut self, session_id: String, cx: &mut Context<Self>) {
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "agent_session_stop",
                    "session_id": session_id,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("停止会话失败: {err}"));
                        } else {
                            this.agent_streaming = false;
                            this.agent_status_text = "已停止（可续接）".into();
                            this.set_toast("已停止当前代理会话进程", cx);
                            this.refresh_agent_panel(cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("停止会话失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn delete_agent_session(&mut self, session_id: String, cx: &mut Context<Self>) {
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "agent_session_delete",
                    "session_id": session_id,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("删除会话失败: {err}"));
                        } else {
                            if this.active_session_id.as_deref() == Some(session_id.as_str()) {
                                this.active_session_id = None;
                                this.agent_messages.clear();
                            }
                            this.set_toast("已删除会话记录", cx);
                            this.refresh_agent_panel(cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("删除会话失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn set_agent_session_config(
        &mut self,
        kind: &str,
        config_id: Option<String>,
        value: String,
        cx: &mut Context<Self>,
    ) {
        let Some(sid) = self.active_session_id.clone() else {
            self.set_toast("请先建立会话再切换模型/模式", cx);
            return;
        };
        let kind_owned = kind.to_owned();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "agent_session_set_config",
                    "session_id": sid,
                    "kind": kind_owned,
                    "config_id": config_id,
                    "value": value,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("更新会话配置失败: {err}"));
                        } else {
                            if v.get("session_meta").is_some_and(|x| x.is_object()) {
                                this.agent_session_meta = Some(v["session_meta"].clone());
                            } else if v.get("meta").is_some_and(|x| x.is_object()) {
                                this.agent_session_meta = Some(v["meta"].clone());
                            }
                            this.set_toast(format!("已切换 {kind_owned} 为 {value}"), cx);
                            this.refresh_agent_panel(cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("更新会话配置失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn attach_native_agent_session(
        &mut self,
        driver_id: String,
        native_session_id: String,
        title: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let cid = self.selected_card_id.clone();
        let perm = self.agent_perm_mode.clone();
        let bridge = self.bridge.clone();
        self.agent_streaming = true;
        self.agent_status_text = "正在接入原生会话…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "agent_session_attach_native",
                    "driver_id": driver_id,
                    "native_session_id": native_session_id,
                    "card_id": cid,
                    "permission_profile": perm,
                    "title": title,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.agent_streaming = false;
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("接入原生会话失败: {err}"));
                            this.agent_status_text = "接入失败".into();
                        } else {
                            if let Some(sid) = v["session"]["session_id"].as_str() {
                                this.active_session_id = Some(sid.to_owned());
                            }
                            this.agent_messages =
                                v["messages"].as_array().cloned().unwrap_or_default();
                            this.agent_status_text = "已就绪".into();
                            this.set_toast("已成功接入宿主原生历史会话", cx);
                            this.resolve_chat_media_paths(cx);
                            this.agent_scroll.scroll_to_bottom();
                            this.refresh_agent_panel(cx);
                        }
                    }
                    Err(e) => {
                        this.error_msg = Some(format!("接入原生会话失败: {e}"));
                        this.agent_status_text = "接入失败".into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn cancel_agent_prompt(&mut self, cx: &mut Context<Self>) {
        let Some(sid) = self.active_session_id.clone() else {
            return;
        };
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let _ = bridge
                .call(json!({
                    "op": "agent_prompt_cancel",
                    "session_id": sid,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.agent_streaming = false;
                this.agent_status_text = "已中止本轮输出".into();
                this.set_toast("已发送中止指令给 AI 代理", cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn reply_agent_permission(
        &mut self,
        request_id: String,
        option_id: String,
        cx: &mut Context<Self>,
    ) {
        let Some(sid) = self.active_session_id.clone() else {
            return;
        };
        self.agent_pending_perm = None;
        let bridge = self.bridge.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "agent_permission_reply",
                    "session_id": sid,
                    "request_id": request_id,
                    "option_id": option_id,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Err(e) = res {
                    this.error_msg = Some(format!("回执权限审批失败: {e}"));
                } else {
                    this.set_toast("已提交权限审批回执", cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn pick_agent_attachment(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("选择要附带给 AI 代理的图片或文件".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                let _ = this.update(cx, |this, cx| {
                    for p in paths {
                        let p_str = p.to_string_lossy().into_owned();
                        let lbl = p
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| p_str.clone());
                        let ext = p
                            .extension()
                            .and_then(|e| e.to_str())
                            .map(|s| s.to_ascii_lowercase())
                            .unwrap_or_default();
                        let media_type = match ext.as_str() {
                            "png" => Some("image/png"),
                            "jpg" | "jpeg" => Some("image/jpeg"),
                            "webp" => Some("image/webp"),
                            "gif" => Some("image/gif"),
                            "md" | "txt" | "json" | "py" | "rs" => Some("text/plain"),
                            _ => None,
                        };
                        this.pending_attachments.push(json!({
                            "path": p_str,
                            "label": lbl,
                            "media_type": media_type,
                        }));
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn start_new_agent_session(
        &mut self,
        driver_override: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let drv = driver_override.unwrap_or_else(|| self.active_driver_id.clone());
        let cid = self.selected_card_id.clone();
        let step_id = self.metro_nodes.get(self.selected_step_idx).map(|n| n.id.clone());
        let perm = self.agent_perm_mode.clone();
        let bridge = self.bridge.clone();
        self.agent_status_text = format!("正在启动 {} …", self.driver_display_name(&drv));
        self.agent_streaming = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "agent_session_start",
                    "card_id": cid,
                    "active_step_id": step_id,
                    "driver_id": drv,
                    "permission_profile": perm,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.agent_streaming = false;
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("启动代理会话失败: {err}"));
                            this.agent_status_text = "启动失败".into();
                        } else {
                            let sid = v["session"]["session_id"].as_str().unwrap_or("").to_owned();
                            if !sid.is_empty() {
                                this.active_session_id = Some(sid);
                            }
                            this.active_driver_id = v["session"]["driver_id"]
                                .as_str()
                                .unwrap_or(&drv)
                                .to_owned();
                            this.agent_messages =
                                v["messages"].as_array().cloned().unwrap_or_default();
                            if v.get("terminal_spec").is_some_and(|x| x.is_object()) {
                                this.agent_terminal_spec = Some(v["terminal_spec"].clone());
                            }
                            if v.get("session_meta").is_some_and(|x| x.is_object()) {
                                this.agent_session_meta = Some(v["session_meta"].clone());
                            }
                            if let Some(cps) = v["checkpoints"].as_array() {
                                this.agent_checkpoints = cps.clone();
                            }
                            this.agent_status_text = "已就绪".into();
                            this.set_toast(
                                format!(
                                    "已新建 {} 协同会话",
                                    this.driver_display_name(&this.active_driver_id)
                                ),
                                cx,
                            );
                            this.agent_scroll.scroll_to_bottom();
                            this.refresh_agent_panel(cx);
                        }
                    }
                    Err(e) => {
                        this.error_msg = Some(format!("启动代理会话失败: {e}"));
                        this.agent_status_text = "启动失败".into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn switch_agent_driver(&mut self, next_driver_id: String, cx: &mut Context<Self>) {
        if next_driver_id == self.active_driver_id && self.active_session_id.is_some() {
            return;
        }
        let cid = self.selected_card_id.clone();
        let from_sid = self.active_session_id.clone();
        let perm = self.agent_perm_mode.clone();
        let step_id = self.metro_nodes.get(self.selected_step_idx).map(|n| n.id.clone());
        let bridge = self.bridge.clone();
        self.active_driver_id = next_driver_id.clone();
        self.agent_status_text = format!("切换至 {} …", self.driver_display_name(&next_driver_id));
        self.agent_streaming = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "agent_session_switch_driver",
                    "card_id": cid,
                    "active_step_id": step_id,
                    "driver_id": next_driver_id,
                    "from_session_id": from_sid,
                    "permission_profile": perm,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.agent_streaming = false;
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("切换代理驱动失败: {err}"));
                            this.agent_status_text = "切换失败".into();
                        } else {
                            if let Some(sid) = v["session"]["session_id"].as_str() {
                                this.active_session_id = Some(sid.to_owned());
                            }
                            this.agent_messages =
                                v["messages"].as_array().cloned().unwrap_or_default();
                            if v.get("terminal_spec").is_some_and(|x| x.is_object()) {
                                this.agent_terminal_spec = Some(v["terminal_spec"].clone());
                            }
                            if v.get("session_meta").is_some_and(|x| x.is_object()) {
                                this.agent_session_meta = Some(v["session_meta"].clone());
                            }
                            this.agent_status_text = "已就绪".into();
                            this.set_toast(
                                format!(
                                    "已切换代理驱动为 {}",
                                    this.driver_display_name(&this.active_driver_id)
                                ),
                                cx,
                            );
                            this.agent_scroll.scroll_to_bottom();
                            this.refresh_agent_panel(cx);
                        }
                    }
                    Err(e) => {
                        this.error_msg = Some(format!("切换代理驱动失败: {e}"));
                        this.agent_status_text = "切换失败".into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_agent_permission(&mut self, cx: &mut Context<Self>) {
        let next = if self.agent_perm_mode == "safe_tune" {
            "card_dev"
        } else {
            "safe_tune"
        };
        self.agent_perm_mode = next.to_owned();
        if let Some(sid) = self.active_session_id.clone() {
            let bridge = self.bridge.clone();
            let next_s = next.to_owned();
            cx.spawn(async move |this, cx| {
                let res = bridge
                    .call(json!({
                        "op": "agent_session_set_permission",
                        "session_id": sid,
                        "permission_profile": next_s,
                    }))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    match res {
                        Ok(v) => {
                            if let Err(err) = check_ok_payload(&v) {
                                this.error_msg = Some(format!("切换权限档位失败: {err}"));
                            } else {
                                let lbl = if next_s == "safe_tune" {
                                    "安全微调档"
                                } else {
                                    "卡带开发档"
                                };
                                this.set_toast(format!("代理权限已切换为：{lbl}"), cx);
                            }
                        }
                        Err(e) => this.error_msg = Some(format!("切换权限档位失败: {e}")),
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }

    pub fn send_agent_prompt(
        &mut self,
        override_text: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.agent_streaming {
            return;
        }
        let txt = override_text
            .unwrap_or_else(|| self.agent_prompt_input.read(cx).value().to_string())
            .trim()
            .to_owned();
        if txt.is_empty() {
            return;
        }
        self.agent_prompt_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.agent_slash_open = false;
        self.agent_driver_menu_open = false;
        self.agent_model_menu_open = false;

        let cid = self.selected_card_id.clone();
        let drv = self.active_driver_id.clone();
        let perm = self.agent_perm_mode.clone();
        let step_id = self.metro_nodes.get(self.selected_step_idx).map(|n| n.id.clone());
        let latest_tid = self
            .selected_trial
            .as_ref()
            .and_then(|t| t["trial_id"].as_str().or_else(|| t["id"].as_str()))
            .map(str::to_owned);
        let picked = self.picked_context.take().map(|(_, v)| v);
        let ann_ids = std::mem::take(&mut self.pending_annotation_ids);
        let attachments = std::mem::take(&mut self.pending_attachments);
        let draft_snapshot = build_draft_spec(
            &self.card_json,
            self.current_catalog_card(),
            self.xray_json.as_ref(),
            &self.effective_inputs,
        );
        let preset_snapshot = self.current_preset_value().cloned();
        let existing_sid = self.active_session_id.clone();
        let bridge = self.bridge.clone();

        // 若是 `/` 命令，先走 `agent_slash_exec`，若返回 `forward_to_agent: true` 则透传至真正代理会话！
        if txt.starts_with('/') {
            self.agent_messages.push(json!({
                "role": "user",
                "sender": "你",
                "text": txt,
            }));
            self.agent_streaming = true;
            self.agent_status_text = format!("执行 {txt} …");
            self.agent_scroll.scroll_to_bottom();
            cx.notify();
            cx.spawn(async move |this, cx| {
                let res = bridge
                    .call(json!({
                        "op": "agent_slash_exec",
                        "card_id": cid,
                        "active_step_id": step_id,
                        "driver_id": drv,
                        "session_id": existing_sid,
                        "command": txt,
                        "spawn_window": false,
                    }))
                    .await;
                match res {
                    Ok(v) if v["forward_to_agent"].as_bool() == Some(true) => {
                        // 透传到代理侧（如 /plan /compact /boost 等）
                        let sid = if let Some(s) = existing_sid.filter(|x| !x.is_empty()) {
                            s
                        } else {
                            match bridge
                                .call(json!({
                                    "op": "agent_session_start",
                                    "card_id": cid,
                                    "active_step_id": step_id,
                                    "driver_id": drv,
                                    "permission_profile": perm,
                                }))
                                .await
                            {
                                Ok(st) if check_ok_payload(&st).is_ok() => st["session"]
                                    ["session_id"]
                                    .as_str()
                                    .unwrap_or("")
                                    .to_owned(),
                                _ => String::new(),
                            }
                        };
                        if !sid.is_empty() {
                            let send_res = bridge
                                .call(json!({
                                    "op": "agent_prompt_send",
                                    "card_id": cid,
                                    "active_step_id": step_id,
                                    "session_id": sid,
                                    "text": txt,
                                    "picked_context": picked,
                                    "annotation_ids": ann_ids,
                                    "attachments": attachments,
                                    "draft_snapshot": draft_snapshot,
                                    "preset_snapshot": preset_snapshot,
                                    "latest_trial_id": latest_tid,
                                }))
                                .await;
                            let read_res = bridge
                                .call(json!({
                                    "op": "agent_session_read",
                                    "session_id": sid,
                                    "limit": 120,
                                }))
                                .await
                                .ok();
                            let _ = this.update(cx, |this, cx| {
                                this.agent_streaming = false;
                                this.agent_live_thinking.clear();
                                this.agent_live_tools.clear();
                                this.agent_status_text = "已就绪".into();
                                this.active_session_id = Some(sid);
                                if let Ok(sv) = send_res {
                                    if let Err(err) = check_ok_payload(&sv) {
                                        this.error_msg = Some(format!("代理斜杠命令失败: {err}"));
                                    }
                                }
                                if let Some(rr) = read_res {
                                    if let Some(msgs) = rr["messages"].as_array() {
                                        this.agent_messages = msgs.clone();
                                    }
                                }
                                this.resolve_chat_media_paths(cx);
                                this.agent_scroll.scroll_to_bottom();
                                cx.notify();
                            });
                            return;
                        }
                    }
                    Ok(v) => {
                        let _ = this.update(cx, |this, cx| {
                            this.agent_streaming = false;
                            this.agent_status_text = "已就绪".into();
                            if let Err(err) = check_ok_payload(&v) {
                                this.error_msg = Some(format!("斜杠命令执行失败: {err}"));
                            } else if v["session_replaced"].as_bool() == Some(true) {
                                // /new /clear /resume 替换了当前会话
                                let sub = v
                                    .get("started")
                                    .or_else(|| v.get("attached"))
                                    .or_else(|| v.get("resumed"))
                                    .unwrap_or(&v);
                                if let Some(sid) = sub["session"]["session_id"].as_str() {
                                    this.active_session_id = Some(sid.to_owned());
                                }
                                if let Some(msgs) = sub["messages"].as_array() {
                                    this.agent_messages = msgs.clone();
                                } else {
                                    this.agent_messages.clear();
                                }
                                if let Some(sm) = sub
                                    .get("session_meta")
                                    .filter(|x| x.is_object())
                                {
                                    this.agent_session_meta = Some(sm.clone());
                                }
                                this.set_toast(
                                    v["summary"].as_str().unwrap_or("已切换/重置会话"),
                                    cx,
                                );
                                this.refresh_agent_panel(cx);
                            } else if v.get("usage_card").is_some_and(|x| x.is_object())
                                || v.get("sessions_card").is_some_and(|x| x.is_object())
                                || v.get("config_card").is_some_and(|x| x.is_object())
                                || v.get("auth_card").is_some_and(|x| x.is_object())
                                || v.get("status_card").is_some_and(|x| x.is_object())
                                || v.get("help_card").is_some_and(|x| x.is_object())
                            {
                                // 完整保留结构化卡片字段以便 agent_and_modals 富卡片渲染！
                                let mut msg_obj = v.clone();
                                msg_obj["role"] = json!("system");
                                msg_obj["sender"] = json!("CF 适配宿主");
                                if msg_obj["text"].as_str().is_none() {
                                    let t = v["summary"]
                                        .as_str()
                                        .or_else(|| v["message"].as_str())
                                        .or_else(|| v["output"].as_str())
                                        .unwrap_or("");
                                    msg_obj["text"] = json!(t);
                                }
                                this.agent_messages.push(msg_obj);
                            } else if v.get("message").is_some_and(|m| m.is_object()) {
                                this.agent_messages.push(v["message"].clone());
                            } else {
                                let out = v["output"]
                                    .as_str()
                                    .or_else(|| v["message"].as_str())
                                    .or_else(|| v["summary"].as_str())
                                    .map(str::to_owned)
                                    .unwrap_or_else(|| {
                                        serde_json::to_string_pretty(&v).unwrap_or_default()
                                    });
                                this.agent_messages.push(json!({
                                    "role": "system",
                                    "sender": "CF 适配宿主",
                                    "text": out,
                                }));
                            }
                            this.agent_scroll.scroll_to_bottom();
                            cx.notify();
                        });
                        return;
                    }
                    Err(e) => {
                        let _ = this.update(cx, |this, cx| {
                            this.agent_streaming = false;
                            this.agent_status_text = "已就绪".into();
                            this.error_msg = Some(format!("斜杠命令失败: {e}"));
                            cx.notify();
                        });
                        return;
                    }
                }
            })
            .detach();
            return;
        }

        // 普通自然语言 Prompt
        self.agent_messages.push(json!({
            "role": "user",
            "sender": "你",
            "text": txt,
        }));
        self.agent_streaming = true;
        self.agent_live_thinking.clear();
        self.agent_live_tools.clear();
        self.agent_status_text = format!("{} 思考中…", self.driver_display_name(&drv));
        self.agent_scroll.scroll_to_bottom();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let sid = if let Some(s) = existing_sid.filter(|x| !x.is_empty()) {
                s
            } else {
                match bridge
                    .call(json!({
                        "op": "agent_session_start",
                        "card_id": cid,
                        "active_step_id": step_id,
                        "driver_id": drv,
                        "permission_profile": perm,
                    }))
                    .await
                {
                    Ok(started) => {
                        if let Err(err) = check_ok_payload(&started) {
                            let _ = this.update(cx, |this, cx| {
                                this.agent_streaming = false;
                                this.agent_status_text = "建连失败".into();
                                this.error_msg = Some(format!("自动建立 AI 会话失败: {err}"));
                                cx.notify();
                            });
                            return;
                        }
                        let new_sid = started["session"]["session_id"]
                            .as_str()
                            .unwrap_or("")
                            .to_owned();
                        let term_spec = started.get("terminal_spec").cloned();
                        let meta_spec = started.get("session_meta").cloned();
                        let _ = this.update(cx, |this, cx| {
                            if !new_sid.is_empty() {
                                this.active_session_id = Some(new_sid.clone());
                            }
                            if let Some(ts) = term_spec.filter(|x| x.is_object()) {
                                this.agent_terminal_spec = Some(ts);
                            }
                            if let Some(ms) = meta_spec.filter(|x| x.is_object()) {
                                this.agent_session_meta = Some(ms);
                            }
                            cx.notify();
                        });
                        new_sid
                    }
                    Err(e) => {
                        let _ = this.update(cx, |this, cx| {
                            this.agent_streaming = false;
                            this.agent_status_text = "建连失败".into();
                            this.error_msg = Some(format!("自动建立 AI 会话失败: {e}"));
                            cx.notify();
                        });
                        return;
                    }
                }
            };

            if sid.is_empty() {
                let _ = this.update(cx, |this, cx| {
                    this.agent_streaming = false;
                    this.error_msg = Some("未能获取有效会话 ID".into());
                    cx.notify();
                });
                return;
            }

            let send_res = bridge
                .call(json!({
                    "op": "agent_prompt_send",
                    "card_id": cid,
                    "active_step_id": step_id,
                    "session_id": sid,
                    "text": txt,
                    "picked_context": picked,
                    "annotation_ids": ann_ids,
                    "attachments": attachments,
                    "draft_snapshot": draft_snapshot,
                    "preset_snapshot": preset_snapshot,
                    "latest_trial_id": latest_tid,
                }))
                .await;

            let read_res = bridge
                .call(json!({
                    "op": "agent_session_read",
                    "session_id": sid,
                    "limit": 120,
                }))
                .await
                .ok();
            let ckpts_res = bridge
                .call(json!({
                    "op": "agent_checkpoint_list",
                    "card_id": cid,
                }))
                .await
                .ok();

            let _ = this.update(cx, |this, cx| {
                this.agent_streaming = false;
                this.agent_live_thinking.clear();
                this.agent_live_tools.clear();
                this.agent_status_text = "已就绪".into();
                match send_res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("AI 代理回复失败: {err}"));
                            this.agent_messages.push(json!({
                                "role": "system",
                                "sender": "错误回执",
                                "text": format!("⚠ {err}"),
                            }));
                        } else {
                            this.error_msg = None;
                        }
                    }
                    Err(e) => {
                        this.error_msg = Some(format!("AI 代理发送失败: {e}"));
                    }
                }
                if let Some(rr) = read_res {
                    if let Some(msgs) = rr["messages"].as_array() {
                        if !msgs.is_empty() {
                            this.agent_messages = msgs.clone();
                        }
                    }
                }
                if let Some(ck) = ckpts_res {
                    if let Some(arr) = ck["checkpoints"].as_array() {
                        this.agent_checkpoints = arr.clone();
                    }
                }
                this.resolve_chat_media_paths(cx);
                this.agent_scroll.scroll_to_bottom();
                cx.notify();
            });
        })
        .detach();
    }

    pub fn cached_image_dims(&self, path: &str) -> Option<(u32, u32)> {
        if let Some(&cached) = self.image_dims_cache.borrow().get(path) {
            return cached;
        }
        let dims = read_image_dimensions(Path::new(path));
        let mut cache = self.image_dims_cache.borrow_mut();
        if cache.len() >= 128 {
            cache.clear();
        }
        cache.insert(path.to_owned(), dims);
        dims
    }

    pub fn fork_agent_session(&mut self, cx: &mut Context<Self>) {
        let Some(sid) = self.active_session_id.clone() else {
            self.set_toast("请先建立会话后再分叉实验分支", cx);
            return;
        };
        let cid = self.selected_card_id.clone();
        let step_id = self.metro_nodes.get(self.selected_step_idx).map(|n| n.id.clone());
        let branch_id = format!(
            "exp-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() % 10000)
                .unwrap_or(1)
        );
        let bridge = self.bridge.clone();
        self.agent_streaming = true;
        self.agent_status_text = format!("正在分叉分支 {branch_id} …");
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "agent_session_fork",
                    "session_id": sid,
                    "branch_id": branch_id,
                    "card_id": cid,
                    "active_step_id": step_id,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.agent_streaming = false;
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("分叉会话失败: {err}"));
                            this.agent_status_text = "分叉失败".into();
                        } else {
                            if let Some(new_sid) = v["session"]["session_id"].as_str() {
                                this.active_session_id = Some(new_sid.to_owned());
                            }
                            if let Some(msgs) = v["messages"].as_array() {
                                this.agent_messages = msgs.clone();
                            }
                            this.agent_status_text = "已就绪".into();
                            this.set_toast(format!("已创建实验分支会话 `{branch_id}`"), cx);
                            this.agent_scroll.scroll_to_bottom();
                            this.refresh_agent_panel(cx);
                        }
                    }
                    Err(e) => {
                        this.error_msg = Some(format!("分叉会话失败: {e}"));
                        this.agent_status_text = "分叉失败".into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn restore_agent_branch(&mut self, branch_id: String, cx: &mut Context<Self>) {
        let cid = self.selected_card_id.clone();
        let cur_sid = self.active_session_id.clone();
        let step_id = self.metro_nodes.get(self.selected_step_idx).map(|n| n.id.clone());
        let bridge = self.bridge.clone();
        self.agent_streaming = true;
        self.agent_status_text = format!("正在切回分支 {branch_id} …");
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "agent_session_restore_branch",
                    "card_id": cid,
                    "active_step_id": step_id,
                    "branch_id": branch_id,
                    "source_session_id": cur_sid,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.agent_streaming = false;
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("恢复分支上下文失败: {err}"));
                            this.agent_status_text = "切换失败".into();
                        } else {
                            if let Some(new_sid) = v["session"]["session_id"].as_str() {
                                this.active_session_id = Some(new_sid.to_owned());
                            }
                            if let Some(msgs) = v["messages"].as_array() {
                                this.agent_messages = msgs.clone();
                            }
                            this.agent_status_text = "已就绪".into();
                            this.set_toast(format!("已恢复至分支 `{branch_id}` 上下文"), cx);
                            this.agent_scroll.scroll_to_bottom();
                            this.refresh_agent_panel(cx);
                        }
                    }
                    Err(e) => {
                        this.error_msg = Some(format!("恢复分支上下文失败: {e}"));
                        this.agent_status_text = "切换失败".into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn compile_preview_current_preset(&mut self, cx: &mut Context<Self>) {
        if !self.card_json.is_object() {
            self.set_toast("卡带定义尚未加载完成", cx);
            return;
        }
        for (k, ent) in &self.slot_inputs {
            self.effective_inputs
                .insert(k.clone(), json!(ent.read(cx).value().to_string()));
        }
        let pid = if self.selected_preset_id.is_empty() {
            "default".to_owned()
        } else {
            self.selected_preset_id.clone()
        };
        let base = self.current_preset_value().cloned().unwrap_or_else(|| json!({"id": pid, "name": "当前预设"}));
        let preset_obj = merge_preset_steps_preserving_strategy(&base, &self.effective_inputs, &self.pause_steps);
        let cid = self.selected_card_id.clone();
        let card_val = self.card_json.clone();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_preset_compile",
                    "card_id": cid,
                    "card": card_val,
                    "preset": preset_obj,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("预设编译预览失败: {err}"));
                        } else {
                            let pretty = serde_json::to_string_pretty(&v)
                                .unwrap_or_else(|_| v.to_string());
                            this.active_modal = AuthorModal::PresetCompilePreview {
                                title: format!("预设编译执行计划预览 · {pid}"),
                                content: pretty,
                            };
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("预设编译预览失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    #[allow(dead_code)]
    pub fn upsert_slot_definition(&mut self, cx: &mut Context<Self>) {
        let slot_id = self.slot_upsert_id_input.read(cx).value().trim().to_owned();
        if slot_id.is_empty() {
            self.set_toast("请先填写要更新的 slot_id", cx);
            return;
        }
        let item_id_raw = self.slot_upsert_item_input.read(cx).value().trim().to_owned();
        let raw_json = self.slot_upsert_editor.read(cx).value().to_string();
        let content: Value = match serde_json::from_str::<Value>(raw_json.trim()) {
            Ok(v) => v,
            Err(e) => {
                self.error_msg = Some(format!("插槽定义 JSON 语法错误: {e}"));
                cx.notify();
                return;
            }
        };
        let cid = self.selected_card_id.clone();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let mut req = json!({
                "op": "author_slot_upsert",
                "card_id": cid,
                "slot_id": slot_id,
                "content": content,
            });
            if !item_id_raw.is_empty() {
                req["item_id"] = json!(item_id_raw);
            }
            let res = bridge.call(req).await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("更新插槽定义失败: {err}"));
                        } else {
                            this.set_toast(format!("已写入插槽定义 `{slot_id}`，正在刷新拓扑"), cx);
                            this.refresh_card_metadata_async(cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("更新插槽定义失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn save_agent_checkpoint(&mut self, cx: &mut Context<Self>) {
        let cid = self.selected_card_id.clone();
        let sid = self.active_session_id.clone();
        let step_lbl = self
            .metro_nodes
            .get(self.selected_step_idx)
            .map(|n| n.label.clone())
            .unwrap_or_else(|| "当前状态".into());
        let latest_tid = self
            .selected_trial
            .as_ref()
            .and_then(|t| t["trial_id"].as_str().or_else(|| t["id"].as_str()))
            .map(str::to_owned);
        let draft_snapshot = build_draft_spec(
            &self.card_json,
            self.current_catalog_card(),
            self.xray_json.as_ref(),
            &self.effective_inputs,
        );
        let preset_snapshot = self.current_preset_value().cloned();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "agent_checkpoint_save",
                    "card_id": cid,
                    "session_id": sid,
                    "kind": "edit",
                    "title": format!("手动快照 · {step_lbl}"),
                    "draft_snapshot": draft_snapshot,
                    "preset_snapshot": preset_snapshot,
                    "latest_trial_id": latest_tid,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("保存快照失败: {err}"));
                        } else {
                            if let Some(arr) = v["checkpoints"].as_array() {
                                this.agent_checkpoints = arr.clone();
                            }
                            this.set_toast("已保存卡带+预设+对话完整检查点快照", cx);
                            this.refresh_agent_panel(cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("保存快照失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn restore_agent_checkpoint(
        &mut self,
        checkpoint_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cid = self.selected_card_id.clone();
        match self.bridge.call_blocking(json!({
            "op": "agent_checkpoint_restore",
            "card_id": cid,
            "checkpoint_id": checkpoint_id,
        })) {
            Ok(v) => {
                if let Err(err) = check_ok_payload(&v) {
                    self.error_msg = Some(format!("还原快照失败: {err}"));
                } else {
                    self.agent_checkpoints_open = false;
                    self.set_toast("已按检查点还原卡带源码与会话", cx);
                    self.load_card(&cid, window, cx);
                }
            }
            Err(e) => self.error_msg = Some(format!("还原快照失败: {e}")),
        }
        cx.notify();
    }

    pub fn launch_agent_cli_terminal(&mut self, spawn_window: bool, cx: &mut Context<Self>) {
        let cid = self.selected_card_id.clone();
        let drv = self.active_driver_id.clone();
        let sid = self.active_session_id.clone();
        let perm = self.agent_perm_mode.clone();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "agent_terminal_launch",
                    "card_id": cid,
                    "session_id": sid,
                    "driver_id": drv,
                    "permission_profile": perm,
                    "spawn_window": spawn_window,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("启动原生 CLI 终端失败: {err}"));
                        } else {
                            if v.get("terminal_spec").is_some_and(|x| x.is_object()) {
                                this.agent_terminal_spec = Some(v["terminal_spec"].clone());
                            } else {
                                this.agent_terminal_spec = Some(v);
                            }
                            if spawn_window {
                                this.set_toast("已零污染挂载 author-mcp 并弹出原生 CLI 终端", cx);
                            }
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("启动原生 CLI 终端失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn save_custom_agent_driver(&mut self, cx: &mut Context<Self>) {
        let cmd = self.custom_drv_cmd_input.read(cx).value().trim().to_owned();
        if cmd.is_empty() {
            self.set_toast("请先填写 CLI 可执行命令名或路径", cx);
            return;
        }
        let args_raw = self.custom_drv_args_input.read(cx).value().trim().to_owned();
        let args: Vec<String> = args_raw
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let slug: String = cmd
            .chars()
            .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || *ch == '_')
            .take(18)
            .collect::<String>()
            .to_ascii_lowercase();
        let id = format!("custom-{}", if slug.is_empty() { "agent" } else { &slug });
        let driver = json!({
            "schema": "relay.agent-driver/1",
            "id": id,
            "name": format!("自定义 ({cmd})"),
            "kind": "acp",
            "command": cmd,
            "acp_args": if args.is_empty() { vec!["acp".to_owned(), "--stdio".to_owned()] } else { args.clone() },
            "pty_args": args,
            "mcp_injection": "cli_flag",
            "system_prompt_mode": "bootstrap_turn",
            "supports_resume": true,
            "supports_fork": false,
            "supports_image": true,
            "supports_terminal": true,
        });
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "agent_driver_save_custom",
                    "driver": driver,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("保存自定义驱动失败: {err}"));
                        } else {
                            if let Some(arr) = v["drivers"].as_array() {
                                this.agent_drivers = arr.clone();
                            }
                            this.set_toast("已注册自定义 AI 代理驱动", cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("保存自定义驱动失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn delete_custom_agent_driver(&mut self, driver_id: String, cx: &mut Context<Self>) {
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "agent_driver_delete_custom",
                    "driver_id": driver_id,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("删除自定义驱动失败: {err}"));
                        } else {
                            if let Some(arr) = v["drivers"].as_array() {
                                this.agent_drivers = arr.clone();
                            }
                            if this.active_driver_id == driver_id {
                                this.active_driver_id = "cf-builtin".into();
                            }
                            this.set_toast(format!("已删除自定义驱动 {driver_id}"), cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("删除自定义驱动失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn jump_to_step_by_id(&mut self, step_id: &str, cx: &mut Context<Self>) {
        if let Some(idx) = self.metro_nodes.iter().position(|n| n.id == step_id) {
            self.selected_step_idx = idx;
            self.focus_canvas_on_step(idx);
            self.load_selected_step_trial(cx);
            cx.notify();
        }
    }

    pub fn open_trial_by_id(&mut self, trial_id: &str, cx: &mut Context<Self>) {
        let tid = trial_id.to_owned();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_trial_read",
                    "trial_id": tid,
                    "include_logs": true,
                    "include_output": true,
                    "include_images": false,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(detail) = res {
                    if check_ok_payload(&detail).is_ok() {
                        let payload = detail
                            .get("trial")
                            .filter(|v| v.is_object())
                            .cloned()
                            .unwrap_or(detail);
                        this.selected_trial = Some(payload);
                        this.selected_visual_idx = 0;
                        this.bbox_draft = None;
                        this.dock_tab = AuthorDockTab::Trial;
                        this.prefs.author_logs_collapsed = false;
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    // ===== 共享插槽旋钮、预设策略无损管理与卡带管理 =====

    pub fn apply_selected_preset_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.effective_inputs.clear();
        self.pause_steps.clear();

        if let Some(card_entry) = self
            .catalog_cards
            .iter()
            .find(|c| c["id"].as_str() == Some(self.selected_card_id.as_str()))
        {
            if let Some(arr) = card_entry["inputs"].as_array() {
                for inp in arr {
                    if let Some(k) = inp["key"].as_str() {
                        self.effective_inputs
                            .insert(k.to_owned(), inp["default"].clone());
                    }
                }
            }
        }
        if let Some(preset) = self
            .presets
            .iter()
            .find(|p| p["id"].as_str() == Some(self.selected_preset_id.as_str()))
        {
            if let Some(obj) = preset["inputs"].as_object() {
                for (k, v) in obj {
                    self.effective_inputs.insert(k.clone(), v.clone());
                }
            }
            if let Some(steps_obj) = preset["steps"].as_object() {
                for (sid, s_cfg) in steps_obj {
                    if s_cfg["pause_after"].as_bool() == Some(true)
                        || s_cfg["gate"]["enabled"].as_bool() == Some(true)
                    {
                        self.pause_steps.insert(sid.clone());
                    }
                }
            }
        }

        self.slot_inputs.clear();
        self.kw_inputs.clear();
        for (k, v) in &self.effective_inputs {
            let s = v.as_str().unwrap_or("").to_owned();
            let ent = cx.new(|cx| InputState::new(window, cx).default_value(s));
            self.slot_inputs.insert(k.clone(), ent);
            let kw_ent = cx.new(|cx| InputState::new(window, cx).placeholder("+ 添加关键词后点新增"));
            self.kw_inputs.insert(k.clone(), kw_ent);
        }
    }

    pub fn rebuild_metro_topology(&mut self) {
        let (mut nodes, arcs) =
            build_metro_topology(&self.card_json, self.xray_json.as_ref(), &self.pause_steps);
        for n in &mut nodes {
            if let Some(tr) = self
                .recent_trials
                .iter()
                .find(|t| t["step_id"].as_str() == Some(n.id.as_str()))
            {
                n.last_duration_ms = tr["elapsed_ms"]
                    .as_u64()
                    .or_else(|| tr["duration_ms"].as_u64());
            }
        }
        self.metro_nodes = nodes;
        self.shared_arcs = arcs;
    }

    pub fn refresh_recent_trials(&mut self, cx: &mut Context<Self>) {
        let cid = self.selected_card_id.clone();
        let step_ids: Vec<String> = self.metro_nodes.iter().map(|n| n.id.clone()).collect();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let mut merged: Vec<Value> = Vec::new();
            let mut seen_ids: HashSet<String> = HashSet::new();

            for sid in &step_ids {
                if let Ok(list) = bridge
                    .call(json!({
                        "op": "author_trial_list",
                        "step_id": sid,
                        "limit": 8,
                    }))
                    .await
                {
                    if let Some(arr) = list["trials"].as_array() {
                        for t in arr {
                            let matches_card =
                                t["card_id"].as_str().is_none_or(|x| x == cid.as_str());
                            if !matches_card {
                                continue;
                            }
                            let tid = t["trial_id"]
                                .as_str()
                                .or_else(|| t["id"].as_str())
                                .unwrap_or("")
                                .to_owned();
                            if !tid.is_empty() && seen_ids.insert(tid) {
                                merged.push(t.clone());
                            }
                        }
                    }
                }
            }
            if merged.is_empty() {
                if let Ok(list) = bridge
                    .call(json!({"op": "author_trial_list", "limit": 50}))
                    .await
                {
                    if let Some(arr) = list["trials"].as_array() {
                        for t in arr {
                            if t["card_id"].as_str().is_none_or(|x| x == cid.as_str()) {
                                merged.push(t.clone());
                            }
                        }
                    }
                }
            }
            merged.sort_by(|a, b| {
                let ea = a["epoch"].as_u64().unwrap_or(0);
                let eb = b["epoch"].as_u64().unwrap_or(0);
                eb.cmp(&ea)
            });

            let _ = this.update(cx, |this, cx| {
                if this.selected_card_id != cid {
                    return;
                }
                this.recent_trials = merged;
                this.rebuild_metro_topology();
                this.load_selected_step_trial(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn load_selected_step_trial(&mut self, cx: &mut Context<Self>) {
        let step_id = self
            .metro_nodes
            .get(self.selected_step_idx)
            .map(|n| n.id.clone())
            .unwrap_or_default();
        let step_trials: Vec<Value> = self
            .recent_trials
            .iter()
            .filter(|t| t["step_id"].as_str() == Some(step_id.as_str()))
            .cloned()
            .collect();
        let primary_tid = step_trials
            .first()
            .or_else(|| self.recent_trials.first())
            .and_then(|t| t["trial_id"].as_str().or_else(|| t["id"].as_str()))
            .map(str::to_owned);
        let baseline_tid = step_trials
            .iter()
            .skip(1)
            .find(|t| t["locked"].as_bool() == Some(true) || t["promoted"].as_bool() == Some(true))
            .or_else(|| step_trials.get(1))
            .and_then(|t| t["trial_id"].as_str().or_else(|| t["id"].as_str()))
            .map(str::to_owned);

        let Some(tid) = primary_tid else {
            self.selected_trial = None;
            self.compare_trial = None;
            cx.notify();
            return;
        };

        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let main_res = bridge
                .call(json!({
                    "op": "author_trial_read",
                    "trial_id": tid,
                    "include_logs": true,
                    "include_output": true,
                    "include_images": false,
                }))
                .await
                .ok();
            let base_res = if let Some(btid) = baseline_tid {
                bridge
                    .call(json!({
                        "op": "author_trial_read",
                        "trial_id": btid,
                        "include_logs": false,
                        "include_output": true,
                        "include_images": false,
                    }))
                    .await
                    .ok()
            } else {
                None
            };
            let _ = this.update(cx, |this, cx| {
                if let Some(detail) = main_res {
                    let payload = detail
                        .get("trial")
                        .filter(|v| v.is_object())
                        .cloned()
                        .unwrap_or(detail);
                    this.selected_trial = Some(payload);
                    this.selected_visual_idx = 0;
                    this.bbox_draft = None;
                }
                if let Some(bdetail) = base_res {
                    let bpayload = bdetail
                        .get("trial")
                        .filter(|v| v.is_object())
                        .cloned()
                        .unwrap_or(bdetail);
                    let cur_same_step = this
                        .compare_trial
                        .as_ref()
                        .and_then(|c| c["step_id"].as_str())
                        == Some(step_id.as_str());
                    if !cur_same_step {
                        this.compare_trial = Some(bpayload);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn set_current_trial_as_compare_baseline(&mut self, cx: &mut Context<Self>) {
        if let Some(tr) = self.selected_trial.clone() {
            let tid = tr["trial_id"]
                .as_str()
                .or_else(|| tr["id"].as_str())
                .unwrap_or("")
                .to_owned();
            self.compare_trial = Some(tr);
            self.set_toast(format!("已将 {tid} 设为并排/洋葱皮对比基线"), cx);
        } else {
            self.set_toast("当前没有可设为基线的试跑记录", cx);
        }
    }

    fn start_event_streams(&self, cx: &mut Context<Self>) {
        let mut rx_ev = self.bridge.subscribe_events();
        let mut rx_ag = self.bridge.subscribe_agent_events();
        let rt_h1 = self.bridge.runtime_handle();
        let rt_h2 = self.bridge.runtime_handle();

        cx.spawn(async move |this, cx| {
            loop {
                let Ok((next, res)) = rt_h1
                    .spawn(async move {
                        let r = rx_ev.recv().await;
                        (rx_ev, r)
                    })
                    .await
                else {
                    break;
                };
                rx_ev = next;
                if let Ok(ev) = res {
                    let _ = this.update(cx, |this, cx| {
                        let step = ev.step_id.unwrap_or_else(|| "flow".into());
                        let lvl = if ev.status.contains("fail") || ev.status.contains("err") {
                            AuthorLogLevel::Err
                        } else if ev.status == "succeeded" || ev.status == "ok" {
                            AuthorLogLevel::Ok
                        } else {
                            AuthorLogLevel::Info
                        };
                        this.push_log(step, lvl, format!("[{}] {}", ev.kind, ev.status));
                        cx.notify();
                    });
                }
            }
        })
        .detach();

        cx.spawn(async move |this, cx| {
            loop {
                let Ok((next, res)) = rt_h2
                    .spawn(async move {
                        let r = rx_ag.recv().await;
                        (rx_ag, r)
                    })
                    .await
                else {
                    break;
                };
                rx_ag = next;
                if let Ok(ev) = res {
                    let v = serde_json::to_value(&ev).unwrap_or(Value::Null);
                    let _ = this.update(cx, |this, cx| {
                        let kind = v["kind"].as_str().unwrap_or("");
                        match kind {
                            "session_state_changed" => {
                                if let Some(st) = v["status"].as_str() {
                                    this.agent_status_text = match st {
                                        "ready" => "已就绪".into(),
                                        "starting" => "连接中…".into(),
                                        "disconnected" => "已断开（点重连续接）".into(),
                                        "error" => {
                                            format!("异常: {}", v["error"].as_str().unwrap_or(""))
                                        }
                                        other => other.to_owned(),
                                    };
                                }
                            }
                            "message_delta" => {
                                this.agent_streaming = true;
                                let delta = v["delta"].as_str().unwrap_or("");
                                if v["channel"].as_str() == Some("thinking") {
                                    this.agent_status_text = "深度思考中…".into();
                                    this.agent_live_thinking.push_str(delta);
                                } else {
                                    if let Some(last) = this.agent_messages.last_mut() {
                                        if last["role"].as_str() == Some("assistant_stream") {
                                            let cur = last["text"].as_str().unwrap_or("");
                                            last["text"] = json!(format!("{cur}{delta}"));
                                        } else {
                                            this.agent_messages.push(json!({
                                                "role": "assistant_stream",
                                                "sender": this.driver_display_name(&this.active_driver_id),
                                                "text": delta,
                                            }));
                                        }
                                    } else {
                                        this.agent_messages.push(json!({
                                            "role": "assistant_stream",
                                            "sender": this.driver_display_name(&this.active_driver_id),
                                            "text": delta,
                                        }));
                                    }
                                }
                                this.agent_scroll.scroll_to_bottom();
                            }
                            "turn_completed" => {
                                this.agent_streaming = false;
                                this.agent_live_thinking.clear();
                                this.agent_live_tools.clear();
                                this.agent_status_text = "已就绪".into();
                                if this
                                    .agent_messages
                                    .last()
                                    .and_then(|m| m["role"].as_str())
                                    == Some("assistant_stream")
                                {
                                    this.agent_messages.pop();
                                }
                                if let Some(msg) = v.get("message") {
                                    this.agent_messages.push(msg.clone());
                                    this.resolve_chat_media_paths(cx);
                                }
                                this.agent_scroll.scroll_to_bottom();
                            }
                            "session_disconnected" => {
                                this.agent_streaming = false;
                                let reason = v["reason"].as_str().unwrap_or("连接已断开");
                                this.agent_status_text = format!("已断开（{reason}）");
                            }
                            "session_meta_updated" => {
                                if let Some(m) = v.get("meta") {
                                    this.agent_session_meta = Some(m.clone());
                                }
                            }
                            "permission_requested" => {
                                this.agent_pending_perm = Some(v.clone());
                                this.agent_scroll.scroll_to_bottom();
                            }
                            "tool_call_update" => {
                                let t = v["title"].as_str().unwrap_or("tool").to_owned();
                                let st = v["status"].as_str().unwrap_or("").to_owned();
                                this.agent_status_text = format!("工具执行: {t} ({st})");
                                if let Some(item) =
                                    this.agent_live_tools.iter_mut().find(|(n, _)| *n == t)
                                {
                                    item.1 = st.clone();
                                } else {
                                    this.agent_live_tools.push((t.clone(), st.clone()));
                                }
                                this.push_log(
                                    "agent",
                                    AuthorLogLevel::Info,
                                    format!("AI 代理工具: {t} ({st})"),
                                );
                                this.agent_scroll.scroll_to_bottom();
                            }
                            "bridge_updated" => {
                                this.push_log(
                                    "mcp",
                                    AuthorLogLevel::Ok,
                                    "外部 AI / MCP 更新了卡带草稿或预设，正在同步刷新",
                                );
                                this.refresh_card_metadata_async(cx);
                                this.refresh_recent_trials(cx);
                            }
                            _ => {}
                        }
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn refresh_card_metadata_async(&mut self, cx: &mut Context<Self>) {
        if self.selected_card_id.is_empty() {
            return;
        }
        let cid = self.selected_card_id.clone();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let insp = bridge.call(json!({"op": "inspect", "card_id": cid})).await.ok();
            let xr = bridge.call(json!({"op": "author_xray", "card_id": cid})).await.ok();
            let pr = bridge.call(json!({"op": "author_presets_list", "card_id": cid})).await.ok();
            let _ = this.update(cx, |this, cx| {
                if this.selected_card_id != cid {
                    return;
                }
                if let Some(i) = insp {
                    if i["card"].is_object() {
                        this.card_json = i["card"].clone();
                    }
                }
                if let Some(x) = xr {
                    this.xray_json = Some(x);
                }
                if let Some(p) = pr {
                    let doc = p.get("presets_doc").or_else(|| p.get("doc"));
                    if let Some(arr) = doc
                        .and_then(|d| d["presets"].as_array())
                        .or_else(|| p["presets"].as_array())
                    {
                        this.presets = arr.clone();
                    }
                }
                this.rebuild_metro_topology();
                cx.notify();
            });
        })
        .detach();
    }

    pub fn mutate_keyword_slot(
        &mut self,
        slot_key: &str,
        remove: Option<&str>,
        add: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cur = self
            .effective_inputs
            .get(slot_key)
            .and_then(Value::as_str)
            .unwrap_or("");
        let mut tags = parse_keyword_tags(cur);
        if let Some(rm) = remove {
            tags.retain(|t| t != rm);
        }
        if let Some(ad) = add {
            let clean = ad.trim();
            if !clean.is_empty() && !tags.iter().any(|t| t == clean) {
                tags.push(clean.to_owned());
            }
        }
        let joined = tags.join(",");
        self.effective_inputs.insert(slot_key.to_owned(), json!(joined));
        if let Some(ent) = self.slot_inputs.get(slot_key) {
            ent.update(cx, |s, cx| s.set_value(joined.clone(), window, cx));
        }
        self.dirty_preset = true;
        self.push_log(
            "slots",
            AuthorLogLevel::Info,
            format!("共享插槽 {slot_key} 已更新（同步作用所有绑定房间）"),
        );
        cx.notify();
    }

    pub fn set_slot_scalar(
        &mut self,
        slot_key: &str,
        val: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.effective_inputs.insert(slot_key.to_owned(), json!(val));
        if let Some(ent) = self.slot_inputs.get(slot_key) {
            ent.update(cx, |s, cx| s.set_value(val.clone(), window, cx));
        }
        self.dirty_preset = true;
        self.push_log("slots", AuthorLogLevel::Info, format!("插槽 {slot_key} = {val}"));
        cx.notify();
    }

    pub fn toggle_step_pause_gate(&mut self, step_id: String, cx: &mut Context<Self>) {
        if self.pause_steps.contains(&step_id) {
            self.pause_steps.remove(&step_id);
            self.push_log(&step_id, AuthorLogLevel::Info, "已切换为 ⚡ 直通执行");
        } else {
            self.pause_steps.insert(step_id.clone());
            self.push_log(
                &step_id,
                AuthorLogLevel::Warn,
                "已开启 🟠 运行停顿口（人工确认后再放行）",
            );
        }
        self.dirty_preset = true;
        self.rebuild_metro_topology();
        cx.notify();
    }

    fn ensure_current_preset_mut(&mut self) -> &mut Value {
        if let Some(idx) = self
            .presets
            .iter()
            .position(|p| p["id"].as_str() == Some(self.selected_preset_id.as_str()))
        {
            return &mut self.presets[idx];
        }
        let pid = if self.selected_preset_id.is_empty() {
            "default".to_owned()
        } else {
            self.selected_preset_id.clone()
        };
        self.selected_preset_id = pid.clone();
        self.presets.push(json!({
            "id": pid,
            "name": "当前预设",
            "inputs": {},
            "steps": {}
        }));
        self.presets.last_mut().unwrap()
    }

    pub fn toggle_step_bypass_in_preset(&mut self, step_id: String, cx: &mut Context<Self>) {
        let preset = self.ensure_current_preset_mut();
        if !preset["steps"].is_object() {
            preset["steps"] = json!({});
        }
        let cur_enabled = preset["steps"][&step_id]["enabled"].as_bool().unwrap_or(true);
        let next_enabled = !cur_enabled;
        if !preset["steps"][&step_id].is_object() {
            preset["steps"][&step_id] = json!({});
        }
        preset["steps"][&step_id]["enabled"] = json!(next_enabled);
        self.dirty_preset = true;
        self.push_log(
            &step_id,
            AuthorLogLevel::Info,
            if next_enabled {
                "已恢复本步骤参与预设执行"
            } else {
                "已设置本步骤在当前预设下旁路跳过"
            },
        );
        self.set_toast(
            if next_enabled {
                "已恢复本步执行（记得点保存*）"
            } else {
                "已标记本步旁路跳过（记得点保存*）"
            },
            cx,
        );
    }

    pub fn toggle_step_stop_after_in_preset(&mut self, step_id: String, cx: &mut Context<Self>) {
        let preset = self.ensure_current_preset_mut();
        let is_same = preset["stop_after"].as_str() == Some(step_id.as_str());
        if is_same {
            if let Some(obj) = preset.as_object_mut() {
                obj.remove("stop_after");
            }
            self.set_toast("已取消本预设的提前终点标记（记得点保存*）", cx);
        } else {
            preset["stop_after"] = json!(step_id);
            self.set_toast("已将本步设为当前预设终点（记得点保存*）", cx);
        }
        self.dirty_preset = true;
    }

    pub fn set_step_mode_in_preset(
        &mut self,
        step_id: String,
        mode_id: String,
        cx: &mut Context<Self>,
    ) {
        let preset = self.ensure_current_preset_mut();
        if !preset["steps"].is_object() {
            preset["steps"] = json!({});
        }
        if !preset["steps"][&step_id].is_object() {
            preset["steps"][&step_id] = json!({});
        }
        preset["steps"][&step_id]["mode"] = json!(mode_id);
        self.dirty_preset = true;
        self.set_toast(format!("步骤 {step_id} 已切换模式（记得点保存*）"), cx);
    }

    /// 构造包含当前未保存插槽与停顿口改动的实时预设快照（用于预设 Diff 对照与保存前自检）。
    pub fn current_working_preset_snapshot(&self) -> Value {
        let existing = self
            .current_preset_value()
            .cloned()
            .unwrap_or_else(|| json!({"id": self.selected_preset_id, "name": "当前预设"}));
        merge_preset_steps_preserving_strategy(&existing, &self.effective_inputs, &self.pause_steps)
    }

    pub fn save_current_preset(&mut self, cx: &mut Context<Self>) {
        for (k, ent) in &self.slot_inputs {
            self.effective_inputs
                .insert(k.clone(), json!(ent.read(cx).value().to_string()));
        }
        let pid = if self.selected_preset_id.is_empty() {
            "default".to_owned()
        } else {
            self.selected_preset_id.clone()
        };
        let existing = self
            .presets
            .iter()
            .find(|p| p["id"].as_str() == Some(pid.as_str()))
            .cloned()
            .unwrap_or_else(|| json!({"id": pid, "name": "当前预设"}));

        let preset_obj =
            merge_preset_steps_preserving_strategy(&existing, &self.effective_inputs, &self.pause_steps);
        let save_diff = compute_preset_human_diff(&existing, &preset_obj, self.xray_json.as_ref());
        let diff_summary = save_diff.one_liner.clone();

        let cid = self.selected_card_id.clone();
        let draft = build_draft_spec(
            &self.card_json,
            self.current_catalog_card(),
            self.xray_json.as_ref(),
            &self.effective_inputs,
        );
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_preset_upsert",
                    "card_id": cid,
                    "preset": preset_obj.clone(),
                }))
                .await;
            let _ = bridge
                .call(json!({
                    "op": "author_sync_draft",
                    "card_id": cid,
                    "draft": draft,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("保存预设失败: {err}"));
                            this.push_log(
                                "preset",
                                AuthorLogLevel::Err,
                                format!("保存预设失败: {err}"),
                            );
                        } else {
                            if let Some(arr) = v
                                .get("presets_doc")
                                .and_then(|d| d["presets"].as_array())
                                .or_else(|| v["presets"].as_array())
                            {
                                this.presets = arr.clone();
                            } else if let Some(slot) = this
                                .presets
                                .iter_mut()
                                .find(|p| p["id"].as_str() == Some(pid.as_str()))
                            {
                                *slot = preset_obj;
                            }
                            this.dirty_preset = false;
                            this.push_log(
                                "preset",
                                AuthorLogLevel::Ok,
                                format!("预设 `{pid}` 已无损落盘保存 · {diff_summary}"),
                            );
                            this.set_toast(format!("已保存预设 · {diff_summary}"), cx);
                        }
                    }
                    Err(e) => {
                        this.error_msg = Some(format!("保存预设失败: {e}"));
                        this.push_log("preset", AuthorLogLevel::Err, format!("保存预设失败: {e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn set_default_preset(
        &mut self,
        preset_obj: Value,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cid = self.selected_card_id.clone();
        let pid = preset_obj["id"].as_str().unwrap_or("").to_owned();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_preset_upsert",
                    "card_id": cid,
                    "preset": preset_obj,
                    "set_default": true,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("设置默认预设失败: {err}"));
                        } else {
                            if let Some(arr) = v
                                .get("presets_doc")
                                .and_then(|d| d["presets"].as_array())
                                .or_else(|| v["presets"].as_array())
                            {
                                this.presets = arr.clone();
                            }
                            this.set_toast(format!("已将预设 `{pid}` 设为本卡带默认预设"), cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("设置默认预设失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn delete_preset_by_id(
        &mut self,
        preset_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cid = self.selected_card_id.clone();
        match self.bridge.call_blocking(json!({
            "op": "author_preset_delete",
            "card_id": cid,
            "preset_id": preset_id,
        })) {
            Ok(v) => {
                if let Err(err) = check_ok_payload(&v) {
                    self.error_msg = Some(format!("删除预设失败: {err}"));
                } else {
                    if let Some(arr) = v
                        .get("presets_doc")
                        .and_then(|d| d["presets"].as_array())
                        .or_else(|| v["presets"].as_array())
                    {
                        self.presets = arr.clone();
                    } else {
                        self.presets
                            .retain(|p| p["id"].as_str() != Some(preset_id.as_str()));
                    }
                    if self.selected_preset_id == preset_id {
                        self.selected_preset_id = self
                            .presets
                            .first()
                            .and_then(|p| p["id"].as_str())
                            .unwrap_or("")
                            .to_owned();
                        self.apply_selected_preset_inputs(window, cx);
                        self.rebuild_metro_topology();
                    }
                    self.set_toast(format!("已删除预设 `{preset_id}`"), cx);
                }
            }
            Err(e) => self.error_msg = Some(format!("删除预设失败: {e}")),
        }
        cx.notify();
    }

    pub fn clone_current_as_new_preset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.new_preset_name_input.read(cx).value().trim().to_owned();
        if name.is_empty() {
            self.set_toast("请先填写新预设名称", cx);
            return;
        }
        for (k, ent) in &self.slot_inputs {
            self.effective_inputs
                .insert(k.clone(), json!(ent.read(cx).value().to_string()));
        }
        let base = self.current_preset_value().cloned().unwrap_or_else(|| json!({}));
        let mut cloned =
            merge_preset_steps_preserving_strategy(&base, &self.effective_inputs, &self.pause_steps);
        let pid = format!(
            "preset-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(1)
        );
        cloned["id"] = json!(pid);
        cloned["name"] = json!(name);
        if let Some(obj) = cloned.as_object_mut() {
            obj.remove("is_default");
        }

        match self.bridge.call_blocking(json!({
            "op": "author_preset_upsert",
            "card_id": self.selected_card_id,
            "preset": cloned,
        })) {
            Ok(v) => {
                if let Err(err) = check_ok_payload(&v) {
                    self.error_msg = Some(format!("新建预设失败: {err}"));
                } else {
                    if let Some(arr) = v
                        .get("presets_doc")
                        .and_then(|d| d["presets"].as_array())
                        .or_else(|| v["presets"].as_array())
                    {
                        self.presets = arr.clone();
                    }
                    self.selected_preset_id = pid;
                    self.dirty_preset = false;
                    self.new_preset_name_input
                        .update(cx, |s, cx| s.set_value("", window, cx));
                    self.apply_selected_preset_inputs(window, cx);
                    self.rebuild_metro_topology();
                    self.set_toast(format!("已克隆全部节点策略并创建新预设「{name}」"), cx);
                }
            }
            Err(e) => self.error_msg = Some(format!("新建预设失败: {e}")),
        }
        cx.notify();
    }

    pub fn scaffold_new_card(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.new_card_title_input.read(cx).value().trim().to_owned();
        let goal = self.new_card_goal_input.read(cx).value().trim().to_owned();
        if title.is_empty() {
            self.set_toast("请先填写新卡带标题", cx);
            return;
        }
        match self.bridge.call_blocking(json!({
            "op": "author_card_scaffold",
            "title": title,
            "goal": goal,
        })) {
            Ok(v) => {
                if let Err(err) = check_ok_payload(&v) {
                    self.error_msg = Some(format!("创建卡带失败: {err}"));
                } else {
                    self.active_modal = AuthorModal::None;
                    self.new_card_title_input
                        .update(cx, |s, cx| s.set_value("", window, cx));
                    self.new_card_goal_input
                        .update(cx, |s, cx| s.set_value("", window, cx));
                    if let Ok(cat) = self.bridge.call_blocking(json!({"op": "catalog"})) {
                        self.catalog_cards = cat["cards"].as_array().cloned().unwrap_or_default();
                    }
                    if let Some(cid) = v["card_id"].as_str() {
                        self.load_card(cid, window, cx);
                    }
                    if let Some(bp) = v["bootstrap_prompt"].as_str().filter(|s| !s.is_empty()) {
                        self.prefs.author_agent_open = true;
                        self.save_prefs();
                        self.agent_prompt_input
                            .update(cx, |s, cx| s.set_value(bp.to_owned(), window, cx));
                    }
                    self.set_toast("已创建新卡带脚手架", cx);
                }
            }
            Err(e) => self.error_msg = Some(format!("创建卡带失败: {e}")),
        }
        cx.notify();
    }

    pub fn delete_card_confirmed(
        &mut self,
        card_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.bridge.call_blocking(json!({
            "op": "author_card_delete",
            "card_id": card_id,
        })) {
            Ok(v) => {
                if let Err(err) = check_ok_payload(&v) {
                    self.error_msg = Some(format!("删除卡带失败: {err}"));
                } else {
                    self.active_modal = AuthorModal::None;
                    self.catalog_cards
                        .retain(|c| c["id"].as_str() != Some(card_id.as_str()));
                    if self.selected_card_id == card_id {
                        if let Some(next_id) = self
                            .catalog_cards
                            .first()
                            .and_then(|c| c["id"].as_str())
                            .map(str::to_owned)
                        {
                            self.load_card(&next_id, window, cx);
                        } else {
                            self.selected_card_id.clear();
                            self.card_json = Value::Null;
                            self.metro_nodes.clear();
                            self.shared_arcs.clear();
                        }
                    }
                    self.set_toast(format!("已从工作区删除卡带 `{card_id}`"), cx);
                }
            }
            Err(e) => self.error_msg = Some(format!("删除卡带失败: {e}")),
        }
        cx.notify();
    }

    // ===== 单点试跑 / 跑到终点 / 真实框选批注 / 转正 / 人工接力 =====

    pub fn run_step_trial(&mut self, run_downstream: bool, cx: &mut Context<Self>) {
        let Some(node) = self.metro_nodes.get(self.selected_step_idx).cloned() else {
            return;
        };
        if !self.card_json.is_object() {
            self.error_msg = Some("当前卡带定义尚未加载完成，无法启动试跑".into());
            cx.notify();
            return;
        }
        for (k, ent) in &self.slot_inputs {
            self.effective_inputs
                .insert(k.clone(), json!(ent.read(cx).value().to_string()));
        }
        self.trial_running = true;
        let mode_lbl = if run_downstream { "跑到终点" } else { "单点试跑本步" };
        self.push_log(
            &node.id,
            AuthorLogLevel::Info,
            format!("启动「{}」· {} …", node.label, mode_lbl),
        );
        self.set_toast(format!("正在执行 {} · {}…", node.label, mode_lbl), cx);

        let bridge = self.bridge.clone();
        let card_obj = self.card_json.clone();
        let step_id = node.id.clone();
        let inputs = Value::Object(self.effective_inputs.clone());
        let preset_id = self.selected_preset_id.clone();
        let inline_preset = self.current_preset_value().map(|pr| {
            merge_preset_steps_preserving_strategy(pr, &self.effective_inputs, &self.pause_steps)
        });
        let stop_after = inline_preset
            .as_ref()
            .and_then(|pr| pr["stop_after"].as_str())
            .map(str::to_owned);

        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_step_trial",
                    "card": card_obj,
                    "step_id": step_id,
                    "default_inputs": inputs,
                    "overrides": inputs,
                    "preset_id": if preset_id.is_empty() { Value::Null } else { json!(preset_id) },
                    "preset": inline_preset,
                    "stop_after": stop_after,
                    "downstream": run_downstream,
                    "auto_upstream": true,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.trial_running = false;
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("试跑失败: {err}"));
                            this.push_log(&step_id, AuthorLogLevel::Err, format!("试跑失败: {err}"));
                            // 即使 ok=false 也把失败详情展示在试跑区，方便一键发给 AI 排查
                            if v.get("trial").is_some_and(|t| t.is_object()) {
                                this.selected_trial = Some(v["trial"].clone());
                            } else if v.is_object() {
                                this.selected_trial = Some(v);
                            }
                            cx.notify();
                            return;
                        }
                        let payload = v
                            .get("trial")
                            .filter(|x| x.is_object())
                            .cloned()
                            .unwrap_or(v);
                        let dur = payload["elapsed_ms"]
                            .as_u64()
                            .or_else(|| payload["duration_ms"].as_u64())
                            .unwrap_or(0);
                        // 将上次选中试跑顺延成对比基线，方便立刻并排/洋葱皮对比！
                        if let Some(prev) = this.selected_trial.take() {
                            if prev["step_id"].as_str() == Some(step_id.as_str()) {
                                this.compare_trial = Some(prev);
                            }
                        }
                        this.selected_trial = Some(payload);
                        this.selected_visual_idx = 0;
                        this.bbox_draft = None;
                        this.push_log(
                            &step_id,
                            AuthorLogLevel::Ok,
                            format!("试跑完成 · 耗时 {:.1}s", dur as f64 / 1000.0),
                        );
                        this.set_toast("本步试跑完成，产出已刷新", cx);
                        this.refresh_recent_trials(cx);
                    }
                    Err(e) => {
                        this.error_msg = Some(format!("试跑失败: {e}"));
                        this.push_log(&step_id, AuthorLogLevel::Err, format!("试跑失败: {e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn submit_trial_annotation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.annotation_input.read(cx).value().trim().to_owned();
        if text.is_empty() {
            return;
        }
        let tid = self
            .selected_trial
            .as_ref()
            .and_then(|t| t["trial_id"].as_str().or_else(|| t["id"].as_str()))
            .unwrap_or("")
            .to_owned();
        if tid.is_empty() {
            self.set_toast("请先执行一次试跑后再提交批注", cx);
            return;
        }
        let step_id = self
            .metro_nodes
            .get(self.selected_step_idx)
            .map(|n| n.id.clone())
            .unwrap_or_default();
        let bbox = self.bbox_draft.unwrap_or(BboxRect {
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
        });
        let img_idx = self.selected_visual_idx;
        self.annotation_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_trial_annotate",
                    "trial_id": tid,
                    "image_index": img_idx,
                    "bbox": {"x": bbox.x, "y": bbox.y, "w": bbox.w, "h": bbox.h},
                    "note": text,
                    "author": "author",
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("提交批注失败: {err}"));
                        } else {
                            if let Some(aid) = v["annotation"]["id"]
                                .as_str()
                                .or_else(|| v["annotation"]["annotation_id"].as_str())
                            {
                                this.pending_annotation_ids.push(aid.to_owned());
                            }
                            this.bbox_draft = None;
                            this.push_log(
                                &step_id,
                                AuthorLogLevel::Ok,
                                format!("已记录实拍批注：{text}"),
                            );
                            this.set_toast("批注与框选坐标已写入快照（下次发消息自动带给 AI）", cx);
                            this.open_trial_by_id(&tid, cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("提交批注失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn promote_selected_trial(&mut self, cx: &mut Context<Self>) {
        let tid = self
            .selected_trial
            .as_ref()
            .and_then(|t| t["trial_id"].as_str().or_else(|| t["id"].as_str()))
            .unwrap_or("")
            .to_owned();
        if tid.is_empty() {
            self.set_toast("当前无选中试跑快照可转正", cx);
            return;
        }
        let step_id = self
            .metro_nodes
            .get(self.selected_step_idx)
            .map(|n| n.id.clone())
            .unwrap_or_default();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_trial_promote",
                    "trial_id": tid,
                    "step_id": step_id,
                    "reason": "作者设计台人工确认视觉与产出达标，转正锁定基线",
                    "approved_by": "author",
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("转正失败: {err}"));
                        } else {
                            if let Some(ref mut tr) = this.selected_trial {
                                tr["locked"] = json!(true);
                                tr["promoted"] = json!(true);
                            }
                            this.push_log(
                                "trial",
                                AuthorLogLevel::Ok,
                                format!("已确认转正锁定快照 {tid}"),
                            );
                            this.set_toast("已确认转正并锁定基线 🔒", cx);
                            this.open_trial_by_id(&tid, cx);
                            this.refresh_recent_trials(cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("转正失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_local_file_via_backend(&mut self, path: String, reveal: bool, cx: &mut Context<Self>) {
        let cid = self.selected_card_id.clone();
        let bridge = self.bridge.clone();
        let fallback_path = path.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_open_local_file",
                    "card_id": cid,
                    "path": path,
                    "reveal": reveal,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                let failed = match res {
                    Ok(v) => check_ok_payload(&v).is_err(),
                    Err(_) => true,
                };
                if failed {
                    open_file_in_os(&fallback_path);
                } else {
                    this.set_toast(if reveal { "已在系统资源管理器定位文件" } else { "已用系统默认程序打开" }, cx);
                }
            });
        })
        .detach();
    }

    pub fn load_human_relay_state(&mut self, cx: &mut Context<Self>) {
        let Some(node) = self.metro_nodes.get(self.selected_step_idx) else {
            return;
        };
        let cid = self.selected_card_id.clone();
        let sid = node.id.clone();
        let vault_id = self
            .xray_json
            .as_ref()
            .and_then(|x| x["steps"][&sid]["vaults"].as_array())
            .and_then(|arr| {
                arr.iter().find_map(|v| {
                    let k = v["kind"].as_str().unwrap_or("");
                    if k == "media_vault" || k == "media" {
                        v["id"].as_str().map(str::to_owned)
                    } else {
                        None
                    }
                })
            });
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_relay_read",
                    "card_id": cid,
                    "step_id": sid,
                    "vault_id": vault_id,
                    "ref_paths": [],
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("读取人工接力态失败: {err}"));
                        } else {
                            this.relay_state = Some(v);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("读取人工接力态失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn scan_relay_downloads(&mut self, cx: &mut Context<Self>) {
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_relay_scan_downloads",
                    "limit": 24,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("扫描下载目录失败: {err}"));
                        } else {
                            this.relay_downloads =
                                v["items"].as_array().cloned().unwrap_or_default();
                            this.set_toast(
                                format!("已扫描本机 Downloads 目录（{} 个媒体文件）", this.relay_downloads.len()),
                                cx,
                            );
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("扫描下载目录失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn submit_relay_item_path(
        &mut self,
        step_id: String,
        item_id: String,
        source_path: String,
        cx: &mut Context<Self>,
    ) {
        let cid = self.selected_card_id.clone();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_relay_submit_item",
                    "card_id": cid,
                    "step_id": step_id,
                    "item_id": item_id,
                    "action": "submit",
                    "source_path": source_path,
                    "status": "approved",
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("填入接力素材失败: {err}"));
                        } else {
                            this.relay_state = Some(v);
                            this.set_toast(format!("已为槽位 {item_id} 填入接力素材"), cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("填入接力素材失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn upload_relay_item_from_disk(
        &mut self,
        step_id: String,
        item_id: String,
        cx: &mut Context<Self>,
    ) {
        let cid = self.selected_card_id.clone();
        let bridge = self.bridge.clone();
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(format!("选择要上传到接力槽位 {item_id} 的媒体文件").into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let fname = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "upload.png".into());
            let bytes = match std::fs::read(&path) {
                Ok(b) => b,
                Err(e) => {
                    let _ = this.update(cx, |this, cx| {
                        this.error_msg = Some(format!("读取本机文件失败: {e}"));
                        cx.notify();
                    });
                    return;
                }
            };
            let b64 = encode_base64(&bytes);
            let res = bridge
                .call(json!({
                    "op": "author_relay_submit_item",
                    "card_id": cid,
                    "step_id": step_id,
                    "item_id": item_id,
                    "action": "submit",
                    "file_name": fname,
                    "data_base64": b64,
                    "status": "approved",
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("上传接力素材失败: {err}"));
                        } else {
                            this.relay_state = Some(v);
                            this.set_toast(format!("已上传 {fname} 到槽位 {item_id}"), cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("上传接力素材失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn mutate_relay_item_status(
        &mut self,
        step_id: String,
        item_id: String,
        status: &'static str,
        note: &'static str,
        cx: &mut Context<Self>,
    ) {
        let cid = self.selected_card_id.clone();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_relay_submit_item",
                    "card_id": cid,
                    "step_id": step_id,
                    "item_id": item_id,
                    "action": "submit",
                    "status": status,
                    "feedback_note": note,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("更新接力状态失败: {err}"));
                        } else {
                            this.relay_state = Some(v);
                            this.set_toast(format!("槽位 {item_id} 已标记为 {status}"), cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("更新接力状态失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn clear_relay_item(&mut self, step_id: String, item_id: String, cx: &mut Context<Self>) {
        let cid = self.selected_card_id.clone();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_relay_submit_item",
                    "card_id": cid,
                    "step_id": step_id,
                    "item_id": item_id,
                    "action": "clear",
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("清空槽位失败: {err}"));
                        } else {
                            this.relay_state = Some(v);
                            this.set_toast(format!("已清空接力槽位 {item_id}"), cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("清空槽位失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ===== 源码、三大外挂仓（文档仓/数据仓/共享媒体仓）与运行态镜像 =====

    pub fn open_selected_step_code(&mut self, cx: &mut Context<Self>) {
        let Some(node) = self.metro_nodes.get(self.selected_step_idx).cloned() else {
            return;
        };
        let step_meta = self.xray_json.as_ref().and_then(|x| x["steps"].get(&node.id));
        let ce = step_meta.and_then(|m| m.get("code_entry"));
        let impl_file = ce
            .and_then(|c| c["file"].as_str())
            .or_else(|| step_meta.and_then(|m| m["impl_file"].as_str()))
            .or_else(|| {
                self.xray_json
                    .as_ref()
                    .and_then(|x| x["slots"]["steps"][&node.id]["impl_file"].as_str())
            })
            .unwrap_or("server.py")
            .to_owned();
        let symbol = ce
            .and_then(|c| c["symbol"].as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let start_line = ce
            .and_then(|c| c["start_line"].as_u64())
            .map(|n| n as usize);
        let end_line = ce
            .and_then(|c| c["end_line"].as_u64())
            .map(|n| n as usize);
        self.open_card_code_file(
            impl_file,
            format!("源码契约与企业体检 · {}", node.label),
            Some(node.id),
            symbol,
            start_line,
            end_line,
            cx,
        );
    }

    /// 一键执行整条卡带的「企业规范整链体检单」：异步扫描全部步骤真实源码，汇总确定性锁死率、密钥红线、跨机边界、副作用与输出契约覆盖度。
    pub fn open_card_enterprise_audit(&mut self, cx: &mut Context<Self>) {
        if self.selected_card_id.is_empty() {
            return;
        }
        self.active_modal = AuthorModal::CardEnterpriseAudit {
            loading: true,
            report: None,
        };
        cx.notify();

        let cid = self.selected_card_id.clone();
        let card_title = self
            .card_json["title"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(&cid)
            .to_owned();
        let bridge = self.bridge.clone();
        let xray = self.xray_json.clone();
        let steps_xray = xray.as_ref().and_then(|x| {
            x.get("steps")
                .filter(|v| v.is_object())
                .or_else(|| x["slots"].get("steps"))
        });

        let mut targets: Vec<(usize, String, String, String, String, bool, usize)> = Vec::new();
        for (idx, node) in self.metro_nodes.iter().enumerate() {
            let meta = steps_xray.and_then(|m| m.get(&node.id));
            let ce = meta.and_then(|m| m.get("code_entry"));
            let rel_file = ce
                .and_then(|c| c["file"].as_str())
                .or_else(|| meta.and_then(|m| m["impl_file"].as_str()))
                .unwrap_or("server.py")
                .to_owned();
            let has_contract = meta
                .and_then(|m| m["output_contract"].as_object())
                .is_some_and(|o| !o.is_empty())
                || ce
                    .and_then(|c| c["interface_spec"].as_str())
                    .is_some_and(|s| !s.trim().is_empty());
            let file_slots = meta
                .and_then(|m| m["slot_ids"].as_array())
                .map(|a| a.len())
                .unwrap_or(0);
            targets.push((
                idx,
                node.id.clone(),
                node.label.clone(),
                node.freedom.clone(),
                rel_file,
                has_contract,
                node.bound_input_keys.len() + file_slots,
            ));
        }

        cx.spawn(async move |this, cx| {
            let mut file_cache: HashMap<String, Result<String, String>> = HashMap::new();
            for (_, _, _, _, rel_file, _, _) in &targets {
                if file_cache.contains_key(rel_file) {
                    continue;
                }
                let res = bridge
                    .call(json!({
                        "op": "author_read_code_file",
                        "card_id": cid,
                        "file": rel_file,
                    }))
                    .await;
                let entry = match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            Err(err)
                        } else {
                            let body = v["content"]
                                .as_str()
                                .or_else(|| v["code"].as_str())
                                .unwrap_or("")
                                .to_owned();
                            Ok(body)
                        }
                    }
                    Err(e) => Err(e.to_string()),
                };
                file_cache.insert(rel_file.clone(), entry);
            }

            let rows: Vec<StepAuditRow> = targets
                .into_iter()
                .map(|(step_idx, step_id, label, freedom, code_path, has_output_contract, slot_count)| {
                    match file_cache.get(&code_path) {
                        Some(Ok(code)) => StepAuditRow {
                            step_idx,
                            step_id,
                            label,
                            audit: Some(analyze_step_code_compliance(&code_path, code, &freedom)),
                            freedom,
                            code_path,
                            read_error: None,
                            has_output_contract,
                            slot_count,
                        },
                        Some(Err(err)) => StepAuditRow {
                            step_idx,
                            step_id,
                            label,
                            freedom,
                            code_path,
                            audit: None,
                            read_error: Some(err.clone()),
                            has_output_contract,
                            slot_count,
                        },
                        None => StepAuditRow {
                            step_idx,
                            step_id,
                            label,
                            freedom,
                            code_path,
                            audit: None,
                            read_error: Some("未找到文件".into()),
                            has_output_contract,
                            slot_count,
                        },
                    }
                })
                .collect();

            let report = build_card_enterprise_audit(&cid, &card_title, rows);
            let _ = this.update(cx, |this, cx| {
                this.push_log(
                    "audit",
                    if report.grade_level == "err" {
                        AuthorLogLevel::Err
                    } else if report.grade_level == "warn" {
                        AuthorLogLevel::Warn
                    } else {
                        AuthorLogLevel::Ok
                    },
                    format!("整链企业体检完成：{}", report.overall_grade),
                );
                this.active_modal = AuthorModal::CardEnterpriseAudit {
                    loading: false,
                    report: Some(report),
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_card_code_file(
        &mut self,
        rel_file: String,
        title_prefix: String,
        step_id: Option<String>,
        symbol: Option<String>,
        start_line: Option<usize>,
        end_line: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        let cid = self.selected_card_id.clone();
        let bridge = self.bridge.clone();
        let sym_req = symbol.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_read_code_file",
                    "card_id": cid,
                    "file": rel_file,
                    "symbol": sym_req,
                    "line_hint": start_line,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("读取源码失败: {err}"));
                        } else {
                            let body = v["content"]
                                .as_str()
                                .or_else(|| v["code"].as_str())
                                .map(str::to_owned)
                                .unwrap_or_else(|| {
                                    serde_json::to_string_pretty(&v).unwrap_or_default()
                                });
                            let focus_start = start_line
                                .or_else(|| v["focus_line"].as_u64().map(|n| n as usize));
                            let focus_end = end_line.or_else(|| {
                                focus_start.map(|s| s.saturating_add(70))
                            });
                            let has_window = focus_start.is_some();
                            this.active_modal = AuthorModal::CodeViewer {
                                title: format!("{title_prefix} ({rel_file})"),
                                path: rel_file,
                                content: body,
                                step_id,
                                symbol,
                                start_line: focus_start,
                                end_line: focus_end,
                                focus_entry_only: has_window,
                            };
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("读取源码失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_vault_modal(
        &mut self,
        vault_id: String,
        title: String,
        kind: &str,
        cx: &mut Context<Self>,
    ) {
        match kind {
            "datastore" => {
                self.datastore_rows.clear();
                self.selected_datastore_row = 0;
                self.ds_sources_tab = false;
                // 切仓彻底清空缓存与同步标记，绝不残留上一个数据仓的 sources.json！
                self.ds_sources_cache.clear();
                self.ds_sources_vault_id = vault_id.clone();
                self.ds_sources_dirty_sync = true;
                self.active_modal = AuthorModal::VaultDatastore {
                    vault_id: vault_id.clone(),
                    title,
                };
                self.query_datastore_rows(vault_id, cx);
            }
            "media" | "media_vault" => {
                self.media_vault_items.clear();
                self.media_cat_filter = "all".into();
                self.media_locked_only = false;
                let cid = self.selected_card_id.clone();
                let vid = vault_id.clone();
                let bridge = self.bridge.clone();
                self.active_modal = AuthorModal::VaultMedia { vault_id, title };
                cx.spawn(async move |this, cx| {
                    let res = bridge
                        .call(json!({
                            "op": "author_media_vault_list",
                            "card_id": cid,
                            "vault_id": vid,
                        }))
                        .await;
                    let _ = this.update(cx, |this, cx| {
                        match res {
                            Ok(v) => {
                                if let Err(err) = check_ok_payload(&v) {
                                    this.error_msg = Some(format!("读取媒体仓失败: {err}"));
                                } else {
                                    this.media_vault_items =
                                        v["items"].as_array().cloned().unwrap_or_default();
                                }
                            }
                            Err(e) => this.error_msg = Some(format!("读取媒体仓失败: {e}")),
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            _ => {
                self.docs_vault_content = None;
                self.docs_vault_files.clear();
                self.docs_raw_mode = false;
                let cid = self.selected_card_id.clone();
                let vid = vault_id.clone();
                let bridge = self.bridge.clone();
                self.active_modal = AuthorModal::VaultDocs { vault_id, title };
                cx.spawn(async move |this, cx| {
                    let open_res = bridge
                        .call(json!({
                            "op": "author_vault_open",
                            "card_id": cid,
                            "vault_id": vid,
                        }))
                        .await;
                    let mut files = Vec::new();
                    let mut content = None;
                    let mut err_msg = None;
                    match open_res {
                        Ok(v) => {
                            if let Err(err) = check_ok_payload(&v) {
                                err_msg = Some(format!("打开文档仓失败: {err}"));
                            } else if let Some(meta) =
                                v.get("docs_vault_meta").filter(|x| x.is_object())
                            {
                                files = meta["files"].as_array().cloned().unwrap_or_default();
                                if let Some(af) =
                                    meta.get("active_file").filter(|x| x.is_object())
                                {
                                    let rel = af["rel_path"].as_str().unwrap_or("").to_owned();
                                    let body = af["content"].as_str().unwrap_or("").to_owned();
                                    if !rel.is_empty() {
                                        content = Some((rel, body));
                                    }
                                }
                            }
                        }
                        Err(e) => err_msg = Some(format!("打开文档仓失败: {e}")),
                    }
                    if content.is_none() {
                        if let Some(first_rel) = files
                            .first()
                            .and_then(|f| f["rel_path"].as_str().or_else(|| f["path"].as_str()))
                            .map(str::to_owned)
                        {
                            if let Ok(r) = bridge
                                .call(json!({
                                    "op": "author_docs_vault_read",
                                    "card_id": cid,
                                    "vault_id": vid,
                                    "rel_path": first_rel,
                                }))
                                .await
                            {
                                if check_ok_payload(&r).is_ok() {
                                    let txt = r["content"].as_str().unwrap_or("").to_owned();
                                    content = Some((first_rel, txt));
                                }
                            }
                        }
                    }
                    let _ = this.update(cx, |this, cx| {
                        if let Some(e) = err_msg {
                            this.error_msg = Some(e);
                        }
                        this.docs_vault_files = files;
                        this.docs_vault_content = content;
                        cx.notify();
                    });
                })
                .detach();
            }
        }
        cx.notify();
    }

    pub fn read_docs_vault_file(
        &mut self,
        vault_id: String,
        rel_path: String,
        cx: &mut Context<Self>,
    ) {
        let cid = self.selected_card_id.clone();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_docs_vault_read",
                    "card_id": cid,
                    "vault_id": vault_id,
                    "rel_path": rel_path,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("读取仓内文档失败: {err}"));
                        } else {
                            let body = v["content"].as_str().unwrap_or("").to_owned();
                            this.docs_vault_content = Some((rel_path, body));
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("读取仓内文档失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn query_datastore_rows(&mut self, vault_id: String, cx: &mut Context<Self>) {
        let cid = self.selected_card_id.clone();
        let q = self.ds_search_input.read(cx).value().trim().to_owned();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_datastore_query",
                    "card_id": cid,
                    "vault_id": vault_id,
                    "q": q,
                    "limit": 60,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("查询数据仓失败: {err}"));
                        } else {
                            // 仅在仍处于同一个数据仓弹窗时写入结果，防止慢请求竞态串仓
                            if this.ds_sources_vault_id == vault_id {
                                this.datastore_rows =
                                    v["items"].as_array().cloned().unwrap_or_default();
                                this.ds_sources_cache = if v["sources_config"].is_object() {
                                    serde_json::to_string_pretty(&v["sources_config"])
                                        .unwrap_or_default()
                                } else {
                                    String::new()
                                };
                                this.ds_sources_dirty_sync = true;
                            }
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("查询数据仓失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn fetch_datastore_now(&mut self, vault_id: String, cx: &mut Context<Self>) {
        let cid = self.selected_card_id.clone();
        let bridge = self.bridge.clone();
        self.set_toast("正在触发上游采集卡带实时补货…", cx);
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_datastore_fetch_now",
                    "card_id": cid,
                    "vault_id": vault_id,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("触发补货失败: {err}"));
                        } else {
                            this.set_toast("上游实时补货完成，正在刷新数据仓记录", cx);
                            this.query_datastore_rows(vault_id, cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("触发补货失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn mutate_datastore_flag(
        &mut self,
        vault_id: String,
        item_id: Value,
        cluster_id: String,
        flag: &'static str,
        cx: &mut Context<Self>,
    ) {
        let cid = self.selected_card_id.clone();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_datastore_mutate",
                    "card_id": cid,
                    "vault_id": vault_id,
                    "action": "set_flag",
                    "id": item_id,
                    "cluster_id": cluster_id,
                    "flag": flag,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("更新策展状态失败: {err}"));
                        } else {
                            this.set_toast(format!("已标记为 {flag}"), cx);
                            this.query_datastore_rows(vault_id, cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("更新策展状态失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    #[allow(dead_code)]
    pub fn save_datastore_sources(&mut self, vault_id: String, cx: &mut Context<Self>) {
        let raw = self.ds_sources_editor.read(cx).value().to_string();
        let raw = raw.trim().to_owned();
        if raw.is_empty() {
            self.set_toast("请先输入有效的信源配置 JSON 对象", cx);
            return;
        }
        let parsed: Value = match serde_json::from_str::<Value>(&raw) {
            Ok(v) if v.is_object() => v,
            Ok(_) => {
                self.error_msg = Some("sources_config 必须是 JSON 对象（以 { 开头）".into());
                cx.notify();
                return;
            }
            Err(e) => {
                self.error_msg = Some(format!("JSON 语法错误: {e}"));
                cx.notify();
                return;
            }
        };
        let cid = self.selected_card_id.clone();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_datastore_mutate",
                    "card_id": cid,
                    "vault_id": vault_id,
                    "action": "save_sources",
                    "sources_config": parsed,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("保存信源配置失败: {err}"));
                        } else {
                            this.set_toast("已保存信源配置 sources.json", cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("保存信源配置失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn upload_media_vault_from_disk(&mut self, vault_id: String, cx: &mut Context<Self>) {
        let cid = self.selected_card_id.clone();
        let cat = if self.media_cat_filter == "all" {
            "character".to_owned()
        } else {
            self.media_cat_filter.clone()
        };
        let bridge = self.bridge.clone();
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("选择要入库共享媒体仓的图片/视频/音频文件".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let fname = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "asset.png".into());
            let stem = Path::new(&fname)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("asset")
                .to_owned();
            let bytes = match std::fs::read(&path) {
                Ok(b) => b,
                Err(e) => {
                    let _ = this.update(cx, |this, cx| {
                        this.error_msg = Some(format!("读取本机文件失败: {e}"));
                        cx.notify();
                    });
                    return;
                }
            };
            let b64 = encode_base64(&bytes);
            let res = bridge
                .call(json!({
                    "op": "author_media_vault_save",
                    "card_id": cid,
                    "vault_id": vault_id,
                    "file_name": fname,
                    "name": stem,
                    "category": cat,
                    "data_base64": b64,
                    "locked_for_reuse": true,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("上传至共享媒体仓失败: {err}"));
                        } else {
                            this.media_vault_items =
                                v["items"].as_array().cloned().unwrap_or_default();
                            this.set_toast(format!("已将 {fname} 入库并锁定复用"), cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("上传至共享媒体仓失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn mutate_media_vault_asset(
        &mut self,
        vault_id: String,
        asset_id: String,
        action: &'static str,
        cx: &mut Context<Self>,
    ) {
        let cid = self.selected_card_id.clone();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "author_media_vault_mutate",
                    "card_id": cid,
                    "vault_id": vault_id,
                    "asset_id": asset_id,
                    "action": action,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("更新媒体资产失败: {err}"));
                        } else {
                            this.media_vault_items =
                                v["items"].as_array().cloned().unwrap_or_default();
                            this.set_toast(
                                if action == "delete" {
                                    "已删除共享媒体资产"
                                } else {
                                    "已切换资产锁定复用状态"
                                },
                                cx,
                            );
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("更新媒体资产失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_runtime_mirror_modal(&mut self, cx: &mut Context<Self>) {
        self.active_modal = AuthorModal::RuntimeMirror;
        let bridge = self.bridge.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = bridge.call(json!({"op": "instance_list"})).await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("读取运行态房间失败: {err}"));
                        } else {
                            this.runtime_mirror_instances =
                                v["instances"].as_array().cloned().unwrap_or_default();
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("读取运行态房间失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn create_runtime_mirror_instance(&mut self, cx: &mut Context<Self>) {
        if self.selected_card_id.is_empty() {
            return;
        }
        for (k, ent) in &self.slot_inputs {
            self.effective_inputs
                .insert(k.clone(), json!(ent.read(cx).value().to_string()));
        }
        let cid = self.selected_card_id.clone();
        let title = self.card_json["title"]
            .as_str()
            .unwrap_or(&cid)
            .to_owned();
        let inputs = Value::Object(self.effective_inputs.clone());
        let preset_id = self.selected_preset_id.clone();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "instance_create",
                    "card_id": cid,
                    "title": format!("{title} · 联调房间"),
                    "inputs": inputs,
                    "preset_id": if preset_id.is_empty() { Value::Null } else { json!(preset_id) },
                    "schedule": {"kind": "manual"},
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("创建联调房间失败: {err}"));
                        } else {
                            this.set_toast("已以当前卡带与预设新建运行态房间", cx);
                            this.open_runtime_mirror_modal(cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("创建联调房间失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_runtime_mirror_instance(
        &mut self,
        instance_id: String,
        enable: bool,
        cx: &mut Context<Self>,
    ) {
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "instance_toggle",
                    "instance_id": instance_id,
                    "enabled": enable,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("切换房间状态失败: {err}"));
                        } else {
                            this.set_toast(if enable { "已恢复房间值班" } else { "已暂停房间值班" }, cx);
                            this.open_runtime_mirror_modal(cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("切换房间状态失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn wake_runtime_mirror_instance(&mut self, instance_id: String, cx: &mut Context<Self>) {
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({
                    "op": "instance_wake",
                    "instance_id": instance_id,
                }))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.error_msg = Some(format!("手跑唤醒失败: {err}"));
                        } else {
                            this.set_toast("已手跑唤醒该运行态房间", cx);
                            this.open_runtime_mirror_modal(cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("手跑唤醒失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn validate_and_open_deploy(&mut self, cx: &mut Context<Self>) {
        let draft = build_draft_spec(
            &self.card_json,
            self.current_catalog_card(),
            self.xray_json.as_ref(),
            &self.effective_inputs,
        );
        self.deploy_report = None;
        self.active_modal = AuthorModal::DeployExport;
        let bridge = self.bridge.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({"op": "author_validate_draft", "draft": draft}))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => this.validate_report = Some(v),
                    Err(e) => {
                        this.validate_report = Some(json!({"ok": false, "error": e}));
                        this.error_msg = Some(format!("草稿校验失败: {e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn execute_deploy_to_runtime(&mut self, cx: &mut Context<Self>) {
        let draft = build_draft_spec(
            &self.card_json,
            self.current_catalog_card(),
            self.xray_json.as_ref(),
            &self.effective_inputs,
        );
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({"op": "author_deploy_to_runtime", "draft": draft}))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.deploy_report = Some(v);
                            this.error_msg = Some(format!("部署失败: {err}"));
                        } else {
                            this.deploy_report = Some(v);
                            this.push_log(
                                "deploy",
                                AuthorLogLevel::Ok,
                                "已将最新卡带与预设同步部署至客户运行台",
                            );
                            this.set_toast("部署至运行台成功", cx);
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("部署失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn execute_export_package(&mut self, cx: &mut Context<Self>) {
        let draft = build_draft_spec(
            &self.card_json,
            self.current_catalog_card(),
            self.xray_json.as_ref(),
            &self.effective_inputs,
        );
        let bridge = self.bridge.clone();
        let rt = bridge.runtime_handle();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(json!({"op": "author_export_package", "draft": draft}))
                .await;
            let res = match res {
                Ok(mut v) => {
                    if check_ok_payload(&v).is_ok() {
                        if let Some(exp_dir_s) = v["export_dir"]
                            .as_str()
                            .or_else(|| v["path"].as_str())
                            .map(str::to_owned)
                        {
                            let exp_dir = std::path::PathBuf::from(&exp_dir_s);
                            let cfcard_path = exp_dir.with_extension("cfcard");
                            let exp_c = exp_dir.clone();
                            let cfc_c = cfcard_path.clone();
                            let pack_res = rt
                                .spawn_blocking(move || crate::pkg_archive::pack_dir_to_cfcard(&exp_c, &cfc_c))
                                .await
                                .ok()
                                .and_then(Result::ok);
                            if let Some(n_files) = pack_res {
                                v["cfcard_path"] = json!(crate::bootstrap::clean_path_str(&cfcard_path));
                                v["cfcard_files"] = json!(n_files);
                            }
                        }
                    }
                    Ok(v)
                }
                Err(e) => Err(e),
            };
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(err) = check_ok_payload(&v) {
                            this.deploy_report = Some(v);
                            this.error_msg = Some(format!("导出失败: {err}"));
                        } else {
                            let cfc_path = v["cfcard_path"].as_str().map(std::path::PathBuf::from);
                            this.deploy_report = Some(v);
                            if let Some(p) = cfc_path {
                                let ps = crate::bootstrap::clean_path_str(&p);
                                let dir_open = p.parent().unwrap_or(&p);
                                open_file_in_os(&crate::bootstrap::clean_path_str(dir_open));
                                this.push_log("export", AuthorLogLevel::Ok, format!("已打包可双击交付的 .cfcard 卡带包：{ps}"));
                                this.set_toast("已导出 .cfcard 单文件卡带包并定位到目录（买家双击即可导入运行台）", cx);
                            } else {
                                this.push_log("export", AuthorLogLevel::Ok, "已导出可分享便携卡带包");
                                this.set_toast("已导出便携分享包", cx);
                            }
                        }
                    }
                    Err(e) => this.error_msg = Some(format!("导出失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn pick_target_for_ai(
        &mut self,
        label: String,
        context_val: Value,
        cx: &mut Context<Self>,
    ) {
        self.picked_context = Some((label.clone(), context_val));
        self.picker_mode = false;
        self.prefs.author_agent_open = true;
        self.save_prefs();
        self.push_log(
            "picker",
            AuthorLogLevel::Info,
            format!("已点选「{label}」送入 AI 助手"),
        );
        self.set_toast(format!("已选中「{label}」，直接在右侧告诉 AI 怎么改即可"), cx);
    }

    /// AI 优先一站式入口：自动打开右侧 AI 助手、挂载精确上下文胶囊，并可选预填或直接发送中文指令。
    pub fn ask_ai_with_context(
        &mut self,
        label: String,
        context_val: Value,
        prompt_text: String,
        auto_send: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_modal = AuthorModal::None;
        self.canvas_open_slot_menu = None;
        self.picked_context = Some((label.clone(), context_val));
        self.prefs.author_agent_open = true;
        self.save_prefs();
        self.refresh_agent_panel(cx);
        if auto_send {
            self.send_agent_prompt(Some(prompt_text), window, cx);
        } else {
            let p_val = prompt_text.clone();
            self.agent_prompt_input.update(cx, |st, cx| {
                st.set_value(p_val, window, cx);
            });
            self.set_toast(format!("已定位「{label}」，按回车或补充你的想法发给 AI"), cx);
        }
        cx.notify();
    }

    pub fn switch_theme(&mut self, variant: CfThemeVariant, cx: &mut Context<Self>) {
        self.theme = variant;
        self.prefs.theme = variant.as_str().to_owned();
        self.save_prefs();
        apply_cf_theme(variant, cx);
        crate::win_shell::sync_window_dark_titlebar(
            "CartridgeFlow · 作者设计台",
            variant.is_dark(),
        );
        cx.notify();
    }

    pub fn copy_text(&mut self, text: String, label: &'static str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.set_toast(format!("已复制{label}"), cx);
    }

    fn handle_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if ev.keystroke.key == "escape" {
            if self.picker_mode {
                self.picker_mode = false;
                cx.notify();
            } else if self.agent_driver_menu_open
                || self.agent_model_menu_open
                || self.agent_slash_open
                || self.step_menu_open
                || self.trial_history_menu_open
                || self.open_enum_slot.is_some()
                || self.canvas_open_slot_menu.is_some()
            {
                self.agent_driver_menu_open = false;
                self.agent_model_menu_open = false;
                self.agent_slash_open = false;
                self.step_menu_open = false;
                self.trial_history_menu_open = false;
                self.open_enum_slot = None;
                self.canvas_open_slot_menu = None;
                cx.notify();
            } else if self.active_modal != AuthorModal::None {
                self.active_modal = AuthorModal::None;
                cx.notify();
            } else if self.dock_expanded_large {
                self.dock_expanded_large = false;
                cx.notify();
            }
        } else if ev.keystroke.modifiers.control && ev.keystroke.key.eq_ignore_ascii_case("b") {
            self.prefs.author_agent_open = !self.prefs.author_agent_open;
            self.save_prefs();
            cx.notify();
        } else if ev.keystroke.modifiers.control && ev.keystroke.key.eq_ignore_ascii_case("k") {
            self.active_modal = AuthorModal::CommandPalette;
            cx.notify();
        }
    }
}

impl Render for AuthorDeskApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let card_title = self.card_json["title"]
            .as_str()
            .unwrap_or(&self.selected_card_id)
            .to_owned();
        let preset_name_full = self
            .presets
            .iter()
            .find(|pr| pr["id"].as_str() == Some(self.selected_preset_id.as_str()))
            .and_then(|pr| pr["name"].as_str())
            .unwrap_or("默认预设");
        let preset_name: String = if preset_name_full.chars().count() > 34 {
            format!("{}…", preset_name_full.chars().take(33).collect::<String>())
        } else {
            preset_name_full.to_owned()
        };

        let total_steps = self.metro_nodes.len();
        let cur_step_no = if total_steps > 0 {
            format!("{:02}", self.selected_step_idx + 1)
        } else {
            "--".to_owned()
        };
        let cur_step_label = self
            .metro_nodes
            .get(self.selected_step_idx)
            .map(|n| n.label.clone())
            .unwrap_or_else(|| "未选步骤".into());
        let is_dark = self.theme.is_dark();

        // 48px Studio 单顶栏（1:1 对齐 Figma Make `Header.tsx`，严禁 macOS 左上角三点）
        let topbar = div()
            .h(px(48.))
            .flex_shrink_0()
            .px(px(14.))
            .bg(c(p.rail))
            .border_b_1()
            .border_color(c(p.border))
            .h_flex()
            .items_center()
            .justify_between()
            .gap(px(10.))
            // 左区：无边框卡带/预设面包屑 + 未保存琥珀胶囊
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("author-card-preset-crumb")
                            .cursor_pointer()
                            .min_w_0()
                            .h_flex()
                            .items_center()
                            .gap(px(6.))
                            .px(px(8.))
                            .py(px(4.))
                            .rounded(px(6.))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_modal = AuthorModal::CardPresetMenu;
                                cx.notify();
                            }))
                            .child(lucide_icon("workflow", 14.0, p.ink_secondary))
                            .child(
                                div()
                                    .min_w_0()
                                    .max_w(px(260.))
                                    .truncate()
                                    .text_size(px(13.5))
                                    .font_bold()
                                    .text_color(c(p.ink))
                                    .child(card_title),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(13.))
                                    .text_color(c(p.ink_muted))
                                    .child("/"),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .max_w(px(200.))
                                    .truncate()
                                    .text_size(px(12.5))
                                    .font_medium()
                                    .text_color(c(p.ink_secondary))
                                    .child(preset_name),
                            )
                            .child(lucide_icon("chevron-down", 12.0, p.ink_muted)),
                    )
                    .when(self.dirty_preset, |d| {
                        d.child(
                            div()
                                .id("author-save-preset-btn")
                                .flex_shrink_0()
                                .cursor_pointer()
                                .px(px(8.))
                                .py(px(3.))
                                .rounded(px(99.))
                                .bg(c(p.warn_soft))
                                .border_1()
                                .border_color(c(p.warn_border))
                                .h_flex()
                                .items_center()
                                .gap(px(5.))
                                .text_xs()
                                .font_semibold()
                                .text_color(c(p.warn))
                                .on_click(cx.listener(|this, _, _, cx| this.save_current_preset(cx)))
                                .child(div().w(px(6.)).h(px(6.)).rounded_full().bg(c(p.warn)))
                                .child("保存修改"),
                        )
                    }),
            )
            // 中区：无外框极简步骤步进器（1:1 对齐 Header.tsx：[<] 01 / 07 · 标题 [>]）
            .child(
                div()
                    .flex_shrink_0()
                    .h_flex()
                    .items_center()
                    .gap(px(2.))
                    .child(
                        div()
                            .id("au-step-prev")
                            .cursor_pointer()
                            .w(px(28.))
                            .h(px(28.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.step_menu_open = false;
                                if this.selected_step_idx > 0 {
                                    this.selected_step_idx -= 1;
                                    this.focus_canvas_on_step(this.selected_step_idx);
                                    this.load_selected_step_trial(cx);
                                    cx.notify();
                                }
                            }))
                            .child(lucide_icon(
                                "chevron-left",
                                15.0,
                                if self.selected_step_idx > 0 {
                                    p.ink_secondary
                                } else {
                                    p.ink_muted
                                },
                            )),
                    )
                    .child(
                        div()
                            .id("au-step-nav-label")
                            .cursor_pointer()
                            .h(px(28.))
                            .px(px(10.))
                            .rounded(px(6.))
                            .when(self.step_menu_open, |d| d.bg(c(p.surface_soft)))
                            .h_flex()
                            .items_center()
                            .gap(px(8.))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.step_menu_open = !this.step_menu_open;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .font_family(MONO_FONT)
                                    .text_size(px(12.))
                                    .text_color(c(p.ink_muted))
                                    .child(format!("{cur_step_no} / {:02}", total_steps)),
                            )
                            .child(div().text_color(c(p.ink_muted)).child("·"))
                            .child(
                                div()
                                    .max_w(px(180.))
                                    .truncate()
                                    .text_size(px(13.))
                                    .font_semibold()
                                    .text_color(c(p.ink))
                                    .child(cur_step_label.clone()),
                            ),
                    )
                    .child(
                        div()
                            .id("au-step-next")
                            .cursor_pointer()
                            .w(px(28.))
                            .h(px(28.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.step_menu_open = false;
                                if this.selected_step_idx + 1 < this.metro_nodes.len() {
                                    this.selected_step_idx += 1;
                                    this.focus_canvas_on_step(this.selected_step_idx);
                                    this.load_selected_step_trial(cx);
                                    cx.notify();
                                }
                            }))
                            .child(lucide_icon(
                                "chevron-right",
                                15.0,
                                if self.selected_step_idx + 1 < total_steps {
                                    p.ink_secondary
                                } else {
                                    p.ink_muted
                                },
                            )),
                    ),
            )
            // 右区：极简主次分层 —— 次要工具用轻图标，焦点留给「AI 助手」与「部署 / 分享」
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_flex()
                    .items_center()
                    .justify_end()
                    .gap(px(4.))
                    .child(
                        div()
                            .id("author-enterprise-audit-btn")
                            .cursor_pointer()
                            .w(px(28.))
                            .h(px(28.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_card_enterprise_audit(cx);
                            }))
                            .child(lucide_icon("shield-check", 14.0, p.ink_muted)),
                    )
                    .child(
                        div()
                            .id("author-runtime-mirror-btn")
                            .cursor_pointer()
                            .w(px(28.))
                            .h(px(28.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_runtime_mirror_modal(cx);
                            }))
                            .child(lucide_icon("activity", 14.0, p.ink_muted)),
                    )
                    .child(
                        div()
                            .id("au-theme-quick")
                            .cursor_pointer()
                            .w(px(28.))
                            .h(px(28.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.switch_theme(this.theme.toggled(), cx);
                            }))
                            .child(lucide_icon(
                                if is_dark { "sun" } else { "moon" },
                                14.0,
                                p.ink_muted,
                            )),
                    )
                    .child(
                        div()
                            .id("author-settings-btn")
                            .cursor_pointer()
                            .w(px(28.))
                            .h(px(28.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_modal = AuthorModal::Settings;
                                cx.notify();
                            }))
                            .child(lucide_icon("settings", 14.0, p.ink_muted)),
                    )
                    .child(div().mx(px(4.)).w(px(1.)).h(px(16.)).bg(c(p.border)))
                    .child(
                        div()
                            .id("author-agent-switch")
                            .cursor_pointer()
                            .h(px(28.))
                            .px(px(10.))
                            .rounded(px(6.))
                            .bg(c(if self.prefs.author_agent_open {
                                p.accent_soft
                            } else {
                                p.surface
                            }))
                            .border_1()
                            .border_color(c(if self.prefs.author_agent_open {
                                p.accent_border
                            } else {
                                p.border
                            }))
                            .h_flex()
                            .items_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.prefs.author_agent_open = !this.prefs.author_agent_open;
                                if !this.prefs.author_agent_open {
                                    this.agent_fullscreen = false;
                                }
                                this.save_prefs();
                                if this.prefs.author_agent_open {
                                    this.refresh_agent_panel(cx);
                                }
                                if !this.canvas_layout_manual {
                                    this.canvas_auto_fitted_key.clear();
                                }
                                cx.notify();
                            }))
                            .child(icon_label(
                                "bot",
                                13.5,
                                if self.prefs.author_agent_open {
                                    p.accent
                                } else {
                                    p.ink
                                },
                                "AI 助手",
                                5.0,
                            )),
                    )
                    .child(
                        div()
                            .id("author-deploy-btn")
                            .ml(px(4.))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.validate_and_open_deploy(cx);
                            }))
                            .child(btn_mono(None, "部署 / 分享", p).h(px(28.)).px(px(12.)).text_size(px(12.))),
                    ),
            );

        let mut main_row = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .bg(c(p.page))
            .flex()
            .flex_row()
            .items_stretch();

        // 100% 满宽主画布 + 底部试跑台（支持一键「放大看结果」展开为宽敞沉浸工作区）
        if !(self.prefs.author_agent_open && self.agent_fullscreen) {
            let center_stage = if self.dock_expanded_large && !self.prefs.author_logs_collapsed {
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .bg(c(p.page))
                    .v_flex()
                    .child(
                        div()
                            .h(px(36.))
                            .flex_shrink_0()
                            .px(px(16.))
                            .bg(c(p.page))
                            .border_b_1()
                            .border_color(c(p.border))
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .text_size(px(12.))
                                    .text_color(c(p.ink_secondary))
                                    .child(lucide_icon("workflow", 13.0, p.accent))
                                    .child(format!("正在宽屏检阅第 {cur_step_no} 步「{cur_step_label}」的结果与设置")),
                            )
                            .child(
                                div()
                                    .id("exit-dock-large-top")
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(3.))
                                    .rounded(px(6.))
                                    .bg(c(p.surface))
                                    .border_1()
                                    .border_color(c(p.border))
                                    .h_flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .text_size(px(12.))
                                    .font_medium()
                                    .text_color(c(p.ink))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.dock_expanded_large = false;
                                        cx.notify();
                                    }))
                                    .child(lucide_icon("chevron-down", 12.5, p.ink_secondary))
                                    .child("恢复流程图与分栏"),
                            ),
                    )
                    .child(self.render_github_bottom_dock(cx))
            } else {
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .bg(c(p.page))
                    .v_flex()
                    .child(self.render_workflow_map_canvas(cx))
                    .child(self.render_github_bottom_dock(cx))
            };
            main_row = main_row.child(center_stage);
        }

        // 可选右侧 AI 代理抽屉（默认收起 0px）
        if self.prefs.author_agent_open {
            main_row = main_row.child(self.render_agent_drawer(cx));
        }

        let mut root = div()
            .id("author-app-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .size_full()
            .relative()
            .font_family(SANS_FONT)
            .bg(c(p.rail))
            .text_color(c(p.ink))
            .text_sm()
            .v_flex()
            .child(topbar)
            .when(self.picker_mode, |d| {
                d.child(
                    div()
                        .px(px(16.))
                        .py(px(6.))
                        .bg(c(p.accent))
                        .text_color(c(p.run_fg))
                        .text_xs()
                        .font_semibold()
                        .h_flex()
                        .justify_between()
                        .child(icon_label(
                            "crosshair",
                            12.5,
                            p.run_fg,
                            "点选提问已开启：点击任意步骤卡片、外挂仓或设置项，直接交给右侧 AI 助手帮你修改或讲解",
                            6.0,
                        ))
                        .child("按 Esc 退出"),
                )
            })
            .child(main_row);

        if let Some(ref err) = self.error_msg {
            let msg: SharedString = err.clone().into();
            root = root.child(
                div()
                    .id("author-error-banner")
                    .cursor_pointer()
                    .absolute()
                    .bottom(px(16.))
                    .left(px(20.))
                    .max_w(px(560.))
                    .px(px(14.))
                    .py(px(9.))
                    .rounded(px(8.))
                    .bg(c(p.err_soft))
                    .border_1()
                    .border_color(c(p.err_border))
                    .text_color(c(p.err))
                    .text_xs()
                    .font_semibold()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.error_msg = None;
                        cx.notify();
                    }))
                    .child(format!("⚠ {msg}  （点击关闭）")),
            );
        }

        if let Some(ref toast) = self.toast_msg {
            let msg: SharedString = toast.clone().into();
            root = root.child(
                div()
                    .id("author-toast-banner")
                    .cursor_pointer()
                    .absolute()
                    .bottom(px(16.))
                    .right(px(20.))
                    .px(px(14.))
                    .py(px(8.))
                    .rounded(px(8.))
                    .bg(c(p.toast_bg))
                    .text_color(c(p.toast_fg))
                    .text_xs()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toast_msg = None;
                        cx.notify();
                    }))
                    .child(msg),
            );
        }

        // 1:1 对齐 `Header.tsx` 居中步骤快速跳转下拉菜单
        if self.step_menu_open {
            root = root.child(
                div()
                    .id("au-step-menu-backdrop")
                    .absolute()
                    .inset_0()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.step_menu_open = false;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .absolute()
                            .top(px(50.))
                            .left_0()
                            .right_0()
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .id("au-step-menu-card")
                                    .w(px(264.))
                                    .p(px(5.))
                                    .rounded(px(10.))
                                    .bg(c(p.rail))
                                    .border_1()
                                    .border_color(c(p.border_strong))
                                    .v_flex()
                                    .gap(px(2.))
                                    .on_click(|_, _, cx| cx.stop_propagation())
                                    .children(self.metro_nodes.iter().enumerate().map(|(si, n)| {
                                        let act = si == self.selected_step_idx;
                                        let tried = n.last_duration_ms.is_some();
                                        let locked = n.freedom == "locked";
                                        div()
                                            .id(SharedString::from(format!("au-step-opt-{si}")))
                                            .cursor_pointer()
                                            .h(px(30.))
                                            .px(px(9.))
                                            .rounded(px(6.))
                                            .bg(c(if act { p.surface_soft } else { p.rail }))
                                            .h_flex()
                                            .items_center()
                                            .gap(px(8.))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.step_menu_open = false;
                                                this.selected_step_idx = si;
                                                this.focus_canvas_on_step(si);
                                                this.load_selected_step_trial(cx);
                                                cx.notify();
                                            }))
                                            .child(
                                                div()
                                                    .font_family(MONO_FONT)
                                                    .text_size(px(11.))
                                                    .text_color(c(p.ink_muted))
                                                    .child(format!("{:02}", si + 1)),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .truncate()
                                                    .text_size(px(12.5))
                                                    .font_medium()
                                                    .text_color(c(if act { p.ink } else { p.ink_secondary }))
                                                    .child(n.label.clone()),
                                            )
                                            .when(tried, |d| d.child(lucide_icon("check", 12.0, p.ok)))
                                            .when(locked, |d| {
                                                d.child(div().text_size(px(10.5)).text_color(c(p.ink_muted)).child("锁死"))
                                            })
                                    })),
                            ),
                    ),
            );
        }

        if self.active_modal != AuthorModal::None {
            root = root.child(self.render_author_modal(window, cx));
        }

        root
    }
}
