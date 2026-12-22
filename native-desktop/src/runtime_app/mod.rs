//! 客户运行台主控制器（全量覆盖 34 个后端 op + 6 种实时推送事件 + 1s 实时计时 + 异步无阻塞 IPC + 完整 WebView 能力对齐）。

pub mod dashboard;
pub mod modals;
pub mod ops_panel;
pub mod room_stage;
pub mod room_tabs;
pub mod state;
pub mod thumbs;

use crate::bootstrap;
use crate::bridge::{RuntimeBridge, check_ok_payload};
use crate::contract::UiPreferences;
use crate::pkg_archive::{import_package_into_runtime, inspect_package_for_import};
use crate::theme::{CfPalette, CfThemeVariant, apply_cf_theme, c, palette};
use crate::widgets::local_tz_offset_mins;
use crate::win_shell::{self, RuntimeTrayHandle, TrayCommand};
use gpui_kit::component::StyledExt;
use gpui_kit::component::input::{InputEvent, InputState};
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
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct RuntimeDeskApp {
    pub bridge: RuntimeBridge,
    pub focus_handle: FocusHandle,
    pub prefs: UiPreferences,
    pub theme: CfThemeVariant,

    // 页面与导航
    pub page: RuntimePage,
    pub dash_filter: DashFilter,
    pub room_tab: RoomTab,
    pub selected_instance_id: Option<String>,
    pub selected_round_idx: usize,
    pub pending_target_round_id: Option<String>,
    pub round_filter: RoundFilter,
    pub log_filter: LogFilter,
    pub log_show_all: bool,
    pub log_follow: bool,
    pub selected_log_idx: usize,
    pub config_section: &'static str,
    pub config_dirty: bool,
    pub policy_expanded: bool,
    pub instance_switcher_open: bool,
    pub room_preset_popover_open: bool,
    pub steps_trace_expanded: bool,
    pub sidebar_collapsed: bool,
    pub settings_advanced_open: bool,
    pub catalog_expanded: bool,
    pub delete_confirm_armed: bool,

    // 后端实时数据快照
    pub catalog_cards: Vec<Value>,
    pub instances: Vec<Value>,
    pub fleet_overview: Value,
    pub supply_chain: Value,
    pub usage_overview: Value,
    pub card_releases: Vec<Value>,
    pub current_detail: Option<Value>,
    pub env_health: Option<Value>,
    pub steward_engine: Option<Value>,
    pub vault_summaries: Vec<Value>,
    pub vault_detail: Option<Value>,
    pub selected_vault_id: Option<String>,
    pub vault_read_content: Option<(String, String)>,
    pub vault_raw_mode: bool,
    pub ds_filter: DatastoreFilter,
    pub round_media_tokens: HashMap<String, String>,
    pub round_view_cache: RefCell<HashMap<String, (u64, ParsedRoundView)>>,
    pub thumb_cache: RefCell<HashMap<(String, u32), PathBuf>>,
    pub thumb_inflight: RefCell<HashSet<(String, u32)>>,
    pub tray_handle: Option<Arc<RuntimeTrayHandle>>,
    pub force_quit_flag: Arc<AtomicBool>,
    pub minimize_to_tray_flag: Arc<AtomicBool>,

    // 实时执行推送态（来自 relay:event）
    pub live_running_instance: Option<String>,
    pub live_step_states: HashMap<String, String>,
    pub live_step_order: Vec<String>,
    pub live_started_at: Option<u64>,
    pub live_tick_epoch: u64,
    pub status_toast: Option<String>,
    pub toast_seq: u64,
    pub action_error: Option<String>,
    pub busy_label: Option<String>,
    pub confirm_policy: String,

    // 弹窗与滚动句柄
    pub active_modal: RuntimeModal,
    pub fleet_scroll: ScrollHandle,
    pub steward_scroll: ScrollHandle,

    // 输入框 Entities（全部使用 gpui-kit 原生 InputState）
    pub round_search_input: Entity<InputState>,
    pub steward_chat_input: Entity<InputState>,
    pub fleet_chat_input: Entity<InputState>,
    pub ds_search_input: Entity<InputState>,
    pub vault_file_search_input: Entity<InputState>,

    // 新建房间表单状态
    pub create_card_idx: usize,
    pub create_selected_preset_id: String,
    pub create_name_input: Entity<InputState>,
    pub create_trigger_kind: String,
    pub create_interval_input: Entity<InputState>,
    pub create_daily_input: Entity<InputState>,
    pub create_missed_input: Entity<InputState>,
    pub create_run_hours_input: Entity<InputState>,
    pub create_max_rounds_input: Entity<InputState>,
    pub create_wake_target: String,
    pub create_input_order: Vec<String>,
    pub create_dynamic_inputs: BTreeMap<String, Entity<InputState>>,

    // 房内设置表单状态
    pub hot_input_order: Vec<String>,
    pub hot_inputs: BTreeMap<String, Entity<InputState>>,
    pub edit_trigger_kind: String,
    pub edit_interval_input: Entity<InputState>,
    pub edit_daily_input: Entity<InputState>,
    pub edit_run_hours_input: Entity<InputState>,
    pub edit_max_rounds_input: Entity<InputState>,
    pub edit_wake_target: String,
    pub edit_wake_fresh_input: Entity<InputState>,
    pub wd_enabled: bool,
    pub wd_empty_streak_input: Entity<InputState>,
    pub wd_reflect_every_input: Entity<InputState>,
    pub room_budget_tokens_input: Entity<InputState>,
    pub room_budget_cost_input: Entity<InputState>,
    pub room_budget_warn_input: Entity<InputState>,
    pub room_budget_spike_input: Entity<InputState>,
    pub room_budget_pause_on_limit: bool,
    pub fleet_budget_tokens_input: Entity<InputState>,
    pub fleet_budget_cost_input: Entity<InputState>,
    pub fleet_budget_warn_input: Entity<InputState>,
    pub fleet_budget_pause_on_limit: bool,

    // 管家引擎配置弹窗表单
    pub se_mode: String,
    pub se_provider_input: Entity<InputState>,
    pub se_protocol: String,
    pub se_base_url_input: Entity<InputState>,
    pub se_model_input: Entity<InputState>,
    pub se_api_key_input: Entity<InputState>,
    pub se_search_key_input: Entity<InputState>,
    pub se_timeout_input: Entity<InputState>,
    pub se_agent_driver_id: String,
    pub se_custom_cmd_input: Entity<InputState>,
    pub se_custom_args_input: Entity<InputState>,
    pub se_custom_protocol: String,
    pub se_test_note: Option<String>,

    // 环境密钥体检表单
    pub env_key_inputs: BTreeMap<String, Entity<InputState>>,
    pub env_status_note: Option<String>,
}

impl Focusable for RuntimeDeskApp {
    fn focus_handle(&self, _cx: &gpui_kit::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl RuntimeDeskApp {
    pub fn new(bridge: RuntimeBridge, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let prefs = UiPreferences::load_from(&UiPreferences::default_path());
        let theme = CfThemeVariant::from_str(&prefs.theme);

        let round_search_input = cx.new(|cx| InputState::new(window, cx).placeholder("筛选轮次/标题/产出/报错…"));
        let steward_chat_input = cx.new(|cx| InputState::new(window, cx).placeholder("跟本房管家说：查失败原因、改排程或调下轮参数…"));
        let fleet_chat_input = cx.new(|cx| InputState::new(window, cx).placeholder("吩咐总控 AI：巡检全部房间、查异常或新建产线…"));
        let ds_search_input = cx.new(|cx| InputState::new(window, cx).placeholder("搜索数据仓标题、来源或摘要…"));
        let vault_file_search_input = cx.new(|cx| InputState::new(window, cx).placeholder("筛选仓内文件名…"));

        let create_name_input = cx.new(|cx| InputState::new(window, cx).placeholder("如：每日 08:00 晨报 / 浅色 UI 巡航"));
        let create_interval_input = cx.new(|cx| InputState::new(window, cx).default_value("3600"));
        let create_daily_input = cx.new(|cx| InputState::new(window, cx).default_value("08:00"));
        let create_missed_input = cx.new(|cx| InputState::new(window, cx).default_value("3"));
        let create_run_hours_input = cx.new(|cx| InputState::new(window, cx).default_value("0"));
        let create_max_rounds_input = cx.new(|cx| InputState::new(window, cx).default_value("0"));

        let edit_interval_input = cx.new(|cx| InputState::new(window, cx).default_value("60"));
        let edit_daily_input = cx.new(|cx| InputState::new(window, cx).default_value("08:00"));
        let edit_run_hours_input = cx.new(|cx| InputState::new(window, cx).default_value("0"));
        let edit_max_rounds_input = cx.new(|cx| InputState::new(window, cx).default_value("0"));
        let edit_wake_fresh_input = cx.new(|cx| InputState::new(window, cx).default_value("0"));
        let wd_empty_streak_input = cx.new(|cx| InputState::new(window, cx).default_value("2"));
        let wd_reflect_every_input = cx.new(|cx| InputState::new(window, cx).default_value("10"));
        let room_budget_tokens_input = cx.new(|cx| InputState::new(window, cx).default_value("0"));
        let room_budget_cost_input = cx.new(|cx| InputState::new(window, cx).default_value("0"));
        let room_budget_warn_input = cx.new(|cx| InputState::new(window, cx).default_value("70"));
        let room_budget_spike_input = cx.new(|cx| InputState::new(window, cx).default_value("0"));
        let fleet_budget_tokens_input = cx.new(|cx| InputState::new(window, cx).default_value("0"));
        let fleet_budget_cost_input = cx.new(|cx| InputState::new(window, cx).default_value("0"));
        let fleet_budget_warn_input = cx.new(|cx| InputState::new(window, cx).default_value("70"));

        let se_provider_input = cx.new(|cx| InputState::new(window, cx).default_value("deepseek"));
        let se_base_url_input = cx.new(|cx| InputState::new(window, cx).placeholder("https://api.deepseek.com/v1"));
        let se_model_input = cx.new(|cx| InputState::new(window, cx).placeholder("deepseek-chat"));
        let se_api_key_input = cx.new(|cx| InputState::new(window, cx).masked(true).placeholder("sk-... 或 env:DEEPSEEK_API_KEY"));
        let se_search_key_input = cx.new(|cx| InputState::new(window, cx).masked(true).placeholder("可选联网搜索密钥（留空不修改）"));
        let se_timeout_input = cx.new(|cx| InputState::new(window, cx).default_value("45"));
        let se_custom_cmd_input = cx.new(|cx| InputState::new(window, cx).placeholder("如 agy.exe / claude / codex"));
        let se_custom_args_input = cx.new(|cx| InputState::new(window, cx).placeholder("空格分隔参数，如 acp --stdio"));

        let mut app = Self {
            bridge: bridge.clone(),
            focus_handle: cx.focus_handle(),
            prefs,
            theme,
            page: RuntimePage::Dashboard,
            dash_filter: DashFilter::All,
            room_tab: RoomTab::Outputs,
            selected_instance_id: None,
            selected_round_idx: 0,
            pending_target_round_id: None,
            round_filter: RoundFilter::All,
            log_filter: LogFilter::All,
            log_show_all: false,
            log_follow: true,
            selected_log_idx: 0,
            config_section: "params",
            config_dirty: false,
            policy_expanded: false,
            instance_switcher_open: false,
            room_preset_popover_open: false,
            steps_trace_expanded: false,
            sidebar_collapsed: false,
            settings_advanced_open: false,
            catalog_expanded: false,
            delete_confirm_armed: false,
            catalog_cards: Vec::new(),
            instances: Vec::new(),
            fleet_overview: Value::Null,
            supply_chain: Value::Null,
            usage_overview: Value::Null,
            card_releases: Vec::new(),
            current_detail: None,
            env_health: None,
            steward_engine: None,
            vault_summaries: Vec::new(),
            vault_detail: None,
            selected_vault_id: None,
            vault_read_content: None,
            vault_raw_mode: false,
            ds_filter: DatastoreFilter::All,
            round_media_tokens: HashMap::new(),
            round_view_cache: RefCell::new(HashMap::new()),
            thumb_cache: RefCell::new(HashMap::new()),
            thumb_inflight: RefCell::new(HashSet::new()),
            tray_handle: None,
            force_quit_flag: Arc::new(AtomicBool::new(false)),
            minimize_to_tray_flag: Arc::new(AtomicBool::new(true)),
            live_running_instance: None,
            live_step_states: HashMap::new(),
            live_step_order: Vec::new(),
            live_started_at: None,
            live_tick_epoch: now_epoch_secs(),
            status_toast: None,
            toast_seq: 0,
            action_error: None,
            busy_label: None,
            confirm_policy: "confirm_high_risk".into(),
            active_modal: RuntimeModal::None,
            fleet_scroll: ScrollHandle::new(),
            steward_scroll: ScrollHandle::new(),
            round_search_input,
            steward_chat_input,
            fleet_chat_input,
            ds_search_input,
            vault_file_search_input,
            create_card_idx: 0,
            create_selected_preset_id: String::new(),
            create_name_input,
            create_trigger_kind: "interval".into(),
            create_interval_input,
            create_daily_input,
            create_missed_input,
            create_run_hours_input,
            create_max_rounds_input,
            create_wake_target: String::new(),
            create_input_order: Vec::new(),
            create_dynamic_inputs: BTreeMap::new(),
            hot_input_order: Vec::new(),
            hot_inputs: BTreeMap::new(),
            edit_trigger_kind: "interval".into(),
            edit_interval_input,
            edit_daily_input,
            edit_run_hours_input,
            edit_max_rounds_input,
            edit_wake_target: String::new(),
            edit_wake_fresh_input,
            wd_enabled: true,
            wd_empty_streak_input,
            wd_reflect_every_input,
            room_budget_tokens_input,
            room_budget_cost_input,
            room_budget_warn_input,
            room_budget_spike_input,
            room_budget_pause_on_limit: true,
            fleet_budget_tokens_input,
            fleet_budget_cost_input,
            fleet_budget_warn_input,
            fleet_budget_pause_on_limit: true,
            se_mode: "api_direct".into(),
            se_provider_input,
            se_protocol: "openai_chat".into(),
            se_base_url_input,
            se_model_input,
            se_api_key_input,
            se_search_key_input,
            se_timeout_input,
            se_agent_driver_id: "antigravity".into(),
            se_custom_cmd_input,
            se_custom_args_input,
            se_custom_protocol: "acp".into(),
            se_test_note: None,
            env_key_inputs: BTreeMap::new(),
            env_status_note: None,
        };

        // 绑定 Enter 回车发送（总控 AI / 本房管家）
        let fleet_in = app.fleet_chat_input.clone();
        cx.subscribe_in(&fleet_in, window, |this, _, ev: &InputEvent, window, cx| {
            if matches!(ev, InputEvent::PressEnter { shift: false, .. }) {
                this.send_fleet_message(None, window, cx);
            }
        })
        .detach();
        let steward_in = app.steward_chat_input.clone();
        cx.subscribe_in(&steward_in, window, |this, _, ev: &InputEvent, window, cx| {
            if matches!(ev, InputEvent::PressEnter { shift: false, .. }) {
                this.send_steward_message(None, window, cx);
            }
        })
        .detach();

        app.minimize_to_tray_flag
            .store(app.prefs.runtime_minimize_to_tray, Ordering::Relaxed);

        // 启动时异步加载全量目录、实例墙、供应链、环境体检与引擎配置（零主线程阻塞）
        app.bootstrap_initial_data(window, cx);
        // 订阅后台 relay:event 实时推送流
        app.start_event_listener(cx);
        // 启动 1 秒实时运行秒表刷新器（兼顾消费 .cfcard 双击交接队列）
        app.start_live_ticker(cx);
        app
    }

    /// 接入 Windows 系统托盘命令通道与关闭拦截标志（点 × 收进托盘守护值班房，右键可彻底退出）。
    pub fn attach_tray_bridge(
        &mut self,
        tray_handle: Arc<RuntimeTrayHandle>,
        mut tray_rx: tokio::sync::mpsc::UnboundedReceiver<TrayCommand>,
        force_quit_flag: Arc<AtomicBool>,
        minimize_to_tray_flag: Arc<AtomicBool>,
        cx: &mut Context<Self>,
    ) {
        minimize_to_tray_flag.store(self.prefs.runtime_minimize_to_tray, Ordering::Relaxed);
        self.tray_handle = Some(tray_handle);
        self.force_quit_flag = force_quit_flag;
        self.minimize_to_tray_flag = minimize_to_tray_flag;

        let rt = self.bridge.runtime_handle();
        cx.spawn(async move |this, cx| {
            loop {
                let recv = rt
                    .spawn(async move {
                        let cmd = tray_rx.recv().await;
                        (tray_rx, cmd)
                    })
                    .await;
                let Ok((next_rx, Some(cmd))) = recv else {
                    break;
                };
                tray_rx = next_rx;
                let ok = this
                    .update(cx, |this, cx| match cmd {
                        TrayCommand::ShowWindow => {
                            if let Some(pending) = win_shell::take_pending_import_handoff() {
                                this.inspect_import_package_path(pending, cx);
                            }
                            cx.notify();
                        }
                        TrayCommand::OpenImport => {
                            this.open_import_package_modal(cx);
                        }
                        TrayCommand::PauseAll => {
                            this.pause_all_active_rooms(cx);
                        }
                        TrayCommand::ToggleAutostart => {
                            let cur = win_shell::is_windows_autostart_enabled("CartridgeFlowRuntime");
                            match win_shell::set_windows_autostart("CartridgeFlowRuntime", !cur) {
                                Ok(()) => this.set_toast(
                                    if !cur {
                                        "已开启开机自动启动客户运行台"
                                    } else {
                                        "已关闭开机自动启动"
                                    },
                                    cx,
                                ),
                                Err(err) => {
                                    this.action_error = Some(err);
                                    cx.notify();
                                }
                            }
                        }
                        TrayCommand::QuitApp => {
                            this.request_force_quit(cx);
                        }
                    })
                    .is_ok();
                if !ok {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn request_force_quit(&mut self, cx: &mut Context<Self>) {
        self.force_quit_flag.store(true, Ordering::SeqCst);
        if let Some(ref th) = self.tray_handle {
            th.shutdown();
        }
        cx.quit();
    }

    pub fn pause_all_active_rooms(&mut self, cx: &mut Context<Self>) {
        let active_ids: Vec<String> = self
            .instances
            .iter()
            .filter(|i| i["status"].as_str() == Some("active"))
            .filter_map(|i| i["id"].as_str().map(str::to_owned))
            .collect();
        if active_ids.is_empty() {
            self.set_toast("当前没有值班中的房间需要暂停", cx);
            return;
        }
        let cnt = active_ids.len();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            for iid in active_ids {
                let _ = bridge
                    .call(RuntimeBridge::req_instance_toggle(&iid, "pause"))
                    .await;
            }
            let _ = this.update(cx, |this, cx| {
                this.set_toast(format!("已通过托盘暂停全部 {cnt} 间值班房间"), cx);
                this.refresh_dashboard(cx);
            });
        })
        .detach();
    }

    pub fn open_import_package_modal(&mut self, cx: &mut Context<Self>) {
        self.active_modal = RuntimeModal::ImportPackage {
            preview: None,
            error: None,
            importing: false,
            installed: None,
        };
        cx.notify();
    }

    pub fn prompt_import_package_path(&mut self, pick_dir: bool, cx: &mut Context<Self>) {
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: !pick_dir,
            directories: pick_dir,
            multiple: false,
            prompt: Some(
                if pick_dir {
                    "选择 CartridgeFlow 便携卡带目录（含 card.json）"
                } else {
                    "选择卡带交付包（.cfcard / .zip）"
                }
                .into(),
            ),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = prompt.await {
                if let Some(first) = paths.into_iter().next() {
                    let _ = this.update(cx, |this, cx| {
                        this.inspect_import_package_path(first, cx);
                    });
                }
            }
        })
        .detach();
    }

    pub fn inspect_import_package_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.active_modal = RuntimeModal::ImportPackage {
            preview: None,
            error: None,
            importing: true,
            installed: None,
        };
        cx.notify();
        let cfg_path = self.bridge.config_path().to_path_buf();
        let rt = self.bridge.runtime_handle();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn_blocking(move || inspect_package_for_import(&path, &cfg_path))
                .await
                .map_err(|e| format!("预检任务中断: {e}"))
                .and_then(|r| r);
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(preview) => {
                        this.active_modal = RuntimeModal::ImportPackage {
                            preview: Some(preview),
                            error: None,
                            importing: false,
                            installed: None,
                        };
                    }
                    Err(err) => {
                        this.active_modal = RuntimeModal::ImportPackage {
                            preview: None,
                            error: Some(err),
                            importing: false,
                            installed: None,
                        };
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn confirm_import_package(&mut self, source_path: PathBuf, cx: &mut Context<Self>) {
        if let RuntimeModal::ImportPackage {
            ref mut importing,
            ref mut error,
            ..
        } = self.active_modal
        {
            *importing = true;
            *error = None;
        }
        cx.notify();
        let cfg_path = self.bridge.config_path().to_path_buf();
        let bridge = self.bridge.clone();
        let rt = bridge.runtime_handle();
        cx.spawn(async move |this, cx| {
            let imp_res = rt
                .spawn_blocking(move || import_package_into_runtime(&source_path, &cfg_path))
                .await
                .map_err(|e| format!("导入任务中断: {e}"))
                .and_then(|r| r);
            match imp_res {
                Ok(outcome) => {
                    let reload_res = bridge.reload_from_disk().await;
                    let cat = bridge.call(RuntimeBridge::req_catalog()).await.ok();
                    let list = bridge.call(RuntimeBridge::req_instance_list()).await.ok();
                    let sc = bridge.call(RuntimeBridge::req_runtime_supply_chain()).await.ok();
                    let _ = this.update(cx, |this, cx| {
                        if let Some(v) = cat {
                            if let Some(arr) = v["cards"].as_array() {
                                this.catalog_cards = arr.clone();
                            }
                        }
                        if let Some(v) = list {
                            if let Some(arr) = v["instances"].as_array() {
                                this.instances = arr.clone();
                            }
                        }
                        if let Some(v) = sc {
                            this.supply_chain = v;
                        }
                        if let Err(err) = reload_res {
                            this.active_modal = RuntimeModal::ImportPackage {
                                preview: None,
                                error: Some(format!("文件已导入，但热重载运行台失败：{err}（重启运行台即可生效）")),
                                importing: false,
                                installed: Some(outcome),
                            };
                        } else {
                            let title = outcome.title.clone();
                            this.active_modal = RuntimeModal::ImportPackage {
                                preview: None,
                                error: None,
                                importing: false,
                                installed: Some(outcome),
                            };
                            this.set_toast(format!("已导入卡带「{title}」并热重载就绪"), cx);
                        }
                        cx.notify();
                    });
                }
                Err(err) => {
                    let _ = this.update(cx, |this, cx| {
                        this.active_modal = RuntimeModal::ImportPackage {
                            preview: None,
                            error: Some(err),
                            importing: false,
                            installed: None,
                        };
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub fn export_diagnostics_bundle(&mut self, cx: &mut Context<Self>) {
        match bootstrap::export_sanitized_diagnostics(
            "CartridgeFlow · 客户运行台",
            self.bridge.config_path(),
            self.catalog_cards.len(),
            self.instances.len(),
            self.env_health.as_ref(),
        ) {
            Ok(path) => {
                let target_open = path.parent().unwrap_or(&path);
                open_file_in_os(&bootstrap::clean_path_str(target_open));
                self.set_toast(
                    format!("已导出脱敏诊断报告并打开目录：{}", bootstrap::clean_path_str(&path)),
                    cx,
                );
            }
            Err(err) => {
                self.action_error = Some(err);
                cx.notify();
            }
        }
    }

    /// 获取降采样缩略图路径：优先命中内存/磁盘缓存；首次遇到高分原图时在后台线程生成缩略图并通知刷新，
    /// 避免 4K 原图直接解码进 GPUI 纹理缓存造成常驻内存膨胀。
    pub fn thumb_or_queue(&self, orig_path: &str, max_edge: u32, cx: &mut Context<Self>) -> Option<PathBuf> {
        let key = (orig_path.to_owned(), max_edge);
        if let Some(hit) = self.thumb_cache.borrow().get(&key).cloned() {
            return Some(hit);
        }
        let src = PathBuf::from(orig_path);
        let cache_dir = thumbs::default_thumb_cache_dir();
        if let Some(fast_hit) = thumbs::try_existing_thumb_fast(&src, &cache_dir, max_edge) {
            self.thumb_cache.borrow_mut().insert(key, fast_hit.clone());
            return Some(fast_hit);
        }
        if !self.thumb_inflight.borrow_mut().insert(key.clone()) {
            return None;
        }
        let rt = self.bridge.runtime_handle();
        let src_bg = src.clone();
        let dir_bg = cache_dir;
        cx.spawn(async move |this, cx| {
            let gen_res = rt
                .spawn_blocking(move || thumbs::ensure_thumbnail_file(&src_bg, &dir_bg, max_edge))
                .await
                .ok()
                .flatten()
                .unwrap_or(src);
            let _ = this.update(cx, |this, cx| {
                this.thumb_inflight.borrow_mut().remove(&key);
                this.thumb_cache.borrow_mut().insert(key, gen_res);
                cx.notify();
            });
        })
        .detach();
        None
    }

    fn start_live_ticker(&self, cx: &mut Context<Self>) {
        let rt = self.bridge.runtime_handle();
        cx.spawn(async move |this, cx| loop {
            let _ = rt
                .spawn(async {
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                })
                .await;
            let keep = this
                .update(cx, |this, cx| {
                    if let Some(pending) = win_shell::take_pending_import_handoff() {
                        this.inspect_import_package_path(pending, cx);
                    }
                    if this.live_running_instance.is_some() {
                        this.live_tick_epoch = now_epoch_secs();
                        cx.notify();
                    }
                })
                .is_ok();
            if !keep {
                break;
            }
        })
        .detach();
    }

    pub fn steward_engine_label(&self) -> String {
        if let Some(eng) = &self.steward_engine {
            let cfg = &eng["config"];
            let mode = cfg["mode"].as_str().unwrap_or("api_direct");
            let prov = cfg["provider"].as_str().unwrap_or("deepseek");
            let model = cfg["model"].as_str().unwrap_or("");
            let has_key = cfg["has_api_key"].as_bool().unwrap_or(false);
            if mode == "agent_driver" {
                let drv = cfg["agent_driver_id"].as_str().unwrap_or("agent");
                return format!("沙箱代理 · {drv}");
            }
            if has_key {
                if !model.is_empty() {
                    return format!("{prov} · {model}");
                }
                return format!("{prov} 直连就绪");
            }
            return "内置规则管家（点击『引擎』配大模型）".into();
        }
        "管家引擎就绪".into()
    }

    pub fn p(&self) -> CfPalette {
        palette(self.theme)
    }

    pub fn save_prefs(&self) {
        let _ = self.prefs.save_to(&UiPreferences::default_path());
    }

    /// 惰性缓存单轮解析结果（消除 `render()` 每秒同步读盘与重复 JSON pretty-print）。
    pub fn cached_round_view(&self, round: &Value) -> ParsedRoundView {
        let (rid, sig) = round_view_cache_key(round);
        {
            let cache = self.round_view_cache.borrow();
            if let Some((cached_sig, cached_view)) = cache.get(&rid) {
                if *cached_sig == sig {
                    return cached_view.clone();
                }
            }
        }
        let parsed = parse_round_view(round);
        let mut cache = self.round_view_cache.borrow_mut();
        if cache.len() >= 32 {
            cache.clear();
        }
        cache.insert(rid, (sig, parsed.clone()));
        parsed
    }

    pub fn set_toast(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.toast_seq = self.toast_seq.wrapping_add(1);
        let my_seq = self.toast_seq;
        self.status_toast = Some(msg.into());
        self.action_error = None;
        cx.notify();
        let rt = self.bridge.runtime_handle();
        cx.spawn(async move |this, cx| {
            let _ = rt
                .spawn(async {
                    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.toast_seq == my_seq {
                    this.status_toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn set_error(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.action_error = Some(msg.into());
        cx.notify();
    }

    pub fn scroll_fleet_to_bottom(&self) {
        self.fleet_scroll.scroll_to_bottom();
    }

    pub fn scroll_steward_to_bottom(&self) {
        self.steward_scroll.scroll_to_bottom();
    }

    pub fn instance_name_by_id(&self, id: &str) -> Option<String> {
        self.instances
            .iter()
            .find(|i| i["id"].as_str() == Some(id))
            .and_then(|i| i["name"].as_str())
            .map(str::to_owned)
    }

    fn bootstrap_initial_data(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 仅快速加载 catalog + instances 供首帧直出，其余耗时探测全部放后台异步
        if let Ok(cat) = self.bridge.call_blocking(RuntimeBridge::req_catalog()) {
            self.catalog_cards = cat["cards"].as_array().cloned().unwrap_or_default();
        }
        if let Ok(list) = self.bridge.call_blocking(RuntimeBridge::req_instance_list()) {
            self.instances = list["instances"].as_array().cloned().unwrap_or_default();
        }
        self.rebuild_create_dynamic_inputs(window, cx);

        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let fl_res = bridge.call(RuntimeBridge::req_fleet_overview()).await;
            let sc_res = bridge.call(RuntimeBridge::req_runtime_supply_chain()).await;
            let env_res = bridge.call(RuntimeBridge::req_runtime_env_health()).await;
            let eng_res = bridge.call(RuntimeBridge::req_steward_engine_get()).await;
            let u_res = bridge.call(RuntimeBridge::req_usage_overview()).await;
            let r_res = bridge.call(RuntimeBridge::req_card_releases_list(None)).await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(v) = fl_res {
                    this.fleet_overview = v;
                }
                if let Ok(v) = sc_res {
                    this.supply_chain = v;
                }
                if let Ok(v) = env_res {
                    this.env_health = Some(v);
                }
                if let Ok(v) = eng_res {
                    if let Some(cp) = v["config"]["confirm_policy"].as_str() {
                        this.confirm_policy = cp.to_owned();
                    }
                    this.steward_engine = Some(v);
                }
                if let Ok(v) = u_res {
                    this.usage_overview = v.get("usage").cloned().unwrap_or(v);
                }
                if let Ok(v) = r_res {
                    this.card_releases = v["releases"].as_array().cloned().unwrap_or_default();
                }
                if this.prefs.runtime_fleet_open {
                    this.scroll_fleet_to_bottom();
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn start_event_listener(&self, cx: &mut Context<Self>) {
        let mut rx = self.bridge.subscribe_events();
        let bridge = self.bridge.clone();
        let rt_handle = bridge.runtime_handle();
        cx.spawn(async move |this, cx| {
            loop {
                let recv_res = rt_handle
                    .spawn(async move {
                        let ev = rx.recv().await;
                        (rx, ev)
                    })
                    .await;
                let Ok((next_rx, ev_res)) = recv_res else {
                    break;
                };
                rx = next_rx;
                match ev_res {
                    Ok(ev) => {
                        let kind = ev.kind.clone();
                        let req_id = ev.request_id.clone();
                        let step_id = ev.step_id.clone();
                        let status = ev.status.clone();
                        let should_refresh = matches!(
                            kind.as_str(),
                            "instance_updated" | "settled" | "recovery_error"
                        );
                        let active_inst = this
                            .update(cx, |this, cx| {
                                match kind.as_str() {
                                    "instance_running" => {
                                        this.live_running_instance = Some(req_id.clone());
                                        this.live_step_states.clear();
                                        this.live_step_order.clear();
                                        let now = now_epoch_secs();
                                        this.live_started_at = Some(now);
                                        this.live_tick_epoch = now;
                                    }
                                    "instance_step" | "step" => {
                                        if let Some(sid) = step_id {
                                            if !this.live_step_order.contains(&sid) {
                                                this.live_step_order.push(sid.clone());
                                            }
                                            this.live_step_states.insert(sid, status.clone());
                                        }
                                    }
                                    "instance_updated" | "settled" => {
                                        if this.live_running_instance.as_deref() == Some(req_id.as_str()) {
                                            this.live_running_instance = None;
                                            this.live_started_at = None;
                                        }
                                    }
                                    "recovery_error" => {
                                        this.action_error = Some(format!("恢复守护告警: {status}"));
                                    }
                                    _ => {}
                                }
                                cx.notify();
                                this.selected_instance_id.clone()
                            })
                            .ok()
                            .flatten();

                        if should_refresh {
                            let list = bridge.call(RuntimeBridge::req_instance_list()).await.ok();
                            let supply = bridge.call(RuntimeBridge::req_runtime_supply_chain()).await.ok();
                            let usage = bridge.call(RuntimeBridge::req_usage_overview()).await.ok();
                            let rels = bridge.call(RuntimeBridge::req_card_releases_list(None)).await.ok();
                            let detail = if let Some(ref iid) = active_inst {
                                bridge.call(RuntimeBridge::req_instance_detail(iid)).await.ok()
                            } else {
                                None
                            };
                            let _ = this.update(cx, |this, cx| {
                                if let Some(l) = list {
                                    this.instances = l["instances"].as_array().cloned().unwrap_or_default();
                                }
                                if let Some(sc) = supply {
                                    this.supply_chain = sc;
                                }
                                if let Some(u) = usage {
                                    this.usage_overview = u.get("usage").cloned().unwrap_or(u);
                                }
                                if let Some(r) = rels {
                                    this.card_releases = r["releases"].as_array().cloned().unwrap_or_default();
                                }
                                if let Some(d) = detail {
                                    this.current_detail = Some(d);
                                }
                                cx.notify();
                            });
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        })
        .detach();
    }

    pub fn refresh_dashboard(&mut self, cx: &mut Context<Self>) {
        let bridge = self.bridge.clone();
        self.busy_label = Some("正在刷新产线墙…".into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let list = bridge.call(RuntimeBridge::req_instance_list()).await;
            let fleet = bridge.call(RuntimeBridge::req_fleet_overview()).await;
            let supply = bridge.call(RuntimeBridge::req_runtime_supply_chain()).await;
            let _ = this.update(cx, |this, cx| {
                this.busy_label = None;
                if let Ok(l) = list {
                    this.instances = l["instances"].as_array().cloned().unwrap_or_default();
                }
                if let Ok(f) = fleet {
                    this.fleet_overview = f;
                }
                if let Ok(s) = supply {
                    this.supply_chain = s;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_instance_room(&mut self, instance_id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.open_instance_room_at_round(instance_id, None, window, cx);
    }

    pub fn open_instance_room_at_round(
        &mut self,
        instance_id: String,
        target_round_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_instance_id = Some(instance_id.clone());
        self.page = RuntimePage::Room;
        self.room_tab = RoomTab::Outputs;
        self.selected_round_idx = 0;
        self.pending_target_round_id = target_round_id;
        self.round_filter = RoundFilter::All;
        self.instance_switcher_open = false;
        self.room_preset_popover_open = false;
        self.delete_confirm_armed = false;
        self.vault_summaries.clear();
        self.vault_detail = None;
        self.selected_vault_id = None;
        self.vault_read_content = None;
        self.round_media_tokens.clear();
        self.action_error = None;
        cx.notify();

        let bridge = self.bridge.clone();
        cx.spawn_in(window, async move |this, cx| {
            let detail_res = bridge.call(RuntimeBridge::req_instance_detail(&instance_id)).await;
            let sc_res = bridge.call(RuntimeBridge::req_runtime_supply_chain()).await.ok();
            let card_id = detail_res
                .as_ref()
                .ok()
                .and_then(|d| d["instance"]["card_id"].as_str())
                .map(str::to_owned);
            let vaults_res = if let Some(ref cid) = card_id {
                bridge.call(RuntimeBridge::req_runtime_vault_list(cid, None)).await.ok()
            } else {
                None
            };
            let _ = this.update_in(cx, |this, window, cx| {
                if let Some(sc) = sc_res {
                    this.supply_chain = sc;
                }
                if let Some(v) = vaults_res {
                    this.vault_summaries = v["vaults"].as_array().cloned().unwrap_or_default();
                }
                match detail_res {
                    Ok(detail) => {
                        if let Some(target_rid) = this.pending_target_round_id.take() {
                            if let Some(rounds) = detail["memory"]["rounds"].as_array() {
                                if let Some(pos) = rounds
                                    .iter()
                                    .rev()
                                    .position(|r| r["round_id"].as_str() == Some(target_rid.as_str()))
                                {
                                    this.selected_round_idx = pos;
                                }
                            }
                        }
                        let first_round_outs = detail["memory"]["rounds"]
                            .as_array()
                            .and_then(|a| a.iter().rev().nth(this.selected_round_idx))
                            .map(|r| r["outputs_summary"].clone());
                        this.current_detail = Some(detail);
                        this.sync_room_settings_inputs(window, cx);
                        if let Some(outs) = first_round_outs {
                            this.resolve_round_media_tokens(outs, cx);
                        }
                        if this.prefs.runtime_steward_open {
                            this.scroll_steward_to_bottom();
                        }
                    }
                    Err(e) => {
                        this.action_error = Some(format!("加载实例房间详情失败: {e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 通过 `runtime_resolve_media` 为当前选中轮次登记安全媒体令牌，供 `runtime_reveal_media` 沙箱定位使用。
    pub fn resolve_round_media_tokens(&mut self, outputs: Value, cx: &mut Context<Self>) {
        if !outputs.is_array() {
            return;
        }
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge.call(RuntimeBridge::req_runtime_resolve_media(outputs)).await;
            if let Ok(v) = res {
                let mut map = HashMap::new();
                if let Some(items) = v["items"].as_array().or_else(|| v["media"].as_array()) {
                    for it in items {
                        if let (Some(p), Some(tok)) = (
                            it["path"].as_str().or_else(|| it["abs_path"].as_str()),
                            it["token"].as_str(),
                        ) {
                            map.insert(p.to_owned(), tok.to_owned());
                        }
                    }
                }
                let _ = this.update(cx, |this, _cx| {
                    this.round_media_tokens.extend(map);
                });
            }
        })
        .detach();
    }

    /// 优先走后端 `runtime_reveal_media` 沙箱定位，无令牌时回退系统定位。
    pub fn reveal_round_media(&mut self, path: String, cx: &mut Context<Self>) {
        if let Some(tok) = self.round_media_tokens.get(&path).cloned() {
            let bridge = self.bridge.clone();
            let fallback = path.clone();
            cx.spawn(async move |this, cx| {
                let res = bridge.call(RuntimeBridge::req_runtime_reveal_media(&tok)).await;
                if res.is_err() {
                    reveal_path_in_os(&fallback, true);
                } else {
                    let _ = this.update(cx, |this, cx| {
                        this.set_toast("已在文件管理器中定位产出文件", cx);
                    });
                }
            })
            .detach();
        } else {
            reveal_path_in_os(&path, true);
        }
    }

    pub fn refresh_fleet_state(&mut self, cx: &mut Context<Self>) {
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let fl = bridge.call(RuntimeBridge::req_fleet_overview()).await;
            let eng = bridge.call(RuntimeBridge::req_steward_engine_get()).await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(f) = fl {
                    this.fleet_overview = f;
                }
                if let Ok(e) = eng {
                    if let Some(cp) = e["config"]["confirm_policy"].as_str() {
                        this.confirm_policy = cp.to_owned();
                    }
                    this.steward_engine = Some(e);
                }
                this.scroll_fleet_to_bottom();
                cx.notify();
            });
        })
        .detach();
    }

    pub fn refresh_current_room(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(iid) = self.selected_instance_id.clone() else {
            return;
        };
        let bridge = self.bridge.clone();
        cx.spawn_in(window, async move |this, cx| {
            let list = bridge.call(RuntimeBridge::req_instance_list()).await.ok();
            let detail = bridge.call(RuntimeBridge::req_instance_detail(&iid)).await.ok();
            let supply = bridge.call(RuntimeBridge::req_runtime_supply_chain()).await.ok();
            let _ = this.update_in(cx, |this, window, cx| {
                if let Some(l) = list {
                    this.instances = l["instances"].as_array().cloned().unwrap_or_default();
                }
                if let Some(sc) = supply {
                    this.supply_chain = sc;
                }
                if let Some(d) = detail {
                    this.current_detail = Some(d);
                    this.sync_room_settings_inputs(window, cx);
                }
                if this.room_tab == RoomTab::Materials {
                    this.load_room_materials(cx);
                }
                if this.prefs.runtime_steward_open {
                    this.scroll_steward_to_bottom();
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn sync_room_settings_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(detail) = self.current_detail.clone() else {
            return;
        };
        let inst = &detail["instance"];
        let card_id = inst["card_id"].as_str().unwrap_or("");
        let card = self
            .catalog_cards
            .iter()
            .find(|c| c["id"].as_str() == Some(card_id))
            .cloned();

        let source_inputs = if inst["pending_inputs"].is_object() {
            &inst["pending_inputs"]
        } else {
            &inst["active_inputs"]
        };

        self.hot_inputs.clear();
        self.hot_input_order.clear();
        if let Some(c_val) = card {
            if let Some(inputs_arr) = c_val["inputs"].as_array() {
                for inp in inputs_arr {
                    let key = inp["key"].as_str().unwrap_or("").to_owned();
                    if key.is_empty() {
                        continue;
                    }
                    let cur = source_inputs[&key]
                        .as_str()
                        .or_else(|| inp["default"].as_str())
                        .unwrap_or("")
                        .to_owned();
                    let ent = cx.new(|cx| InputState::new(window, cx).default_value(cur));
                    self.hot_input_order.push(key.clone());
                    self.hot_inputs.insert(key, ent);
                }
            }
        }

        // 排程与看门狗表单同步
        self.edit_trigger_kind = inst["trigger"]["kind"]
            .as_str()
            .unwrap_or("manual")
            .to_owned();
        let interval_s = inst["trigger"]["interval_secs"].as_u64().unwrap_or(60).to_string();
        let daily_t = inst["trigger"]["daily_time"].as_str().unwrap_or("08:00").to_owned();
        let max_r = inst["watchdog"]["max_rounds_remaining"]
            .as_u64()
            .unwrap_or(0)
            .to_string();
        let wake_fresh = inst["watchdog"]["auto_wake_on_fresh_count"]
            .as_u64()
            .unwrap_or(0)
            .to_string();
        self.edit_wake_target = inst["watchdog"]["on_complete_wake_instance_id"]
            .as_str()
            .unwrap_or("")
            .to_owned();
        self.wd_enabled = inst["watchdog"]["enabled"].as_bool().unwrap_or(true);
        let empty_st = inst["watchdog"]["empty_output_streak_threshold"]
            .as_u64()
            .unwrap_or(2)
            .to_string();
        let refl_n = inst["watchdog"]["reflect_every_n_rounds"]
            .as_u64()
            .unwrap_or(10)
            .to_string();

        let rem_hours = inst["watchdog"]["auto_pause_at_epoch"]
            .as_u64()
            .map(|ep| {
                let now = now_epoch_secs();
                if ep > now {
                    format!("{:.1}", (ep - now) as f64 / 3600.0)
                } else {
                    "0".into()
                }
            })
            .unwrap_or_else(|| "0".into());

        self.edit_interval_input.update(cx, |s, cx| s.set_value(interval_s, window, cx));
        self.edit_daily_input.update(cx, |s, cx| s.set_value(daily_t, window, cx));
        self.edit_run_hours_input.update(cx, |s, cx| s.set_value(rem_hours, window, cx));
        self.edit_max_rounds_input.update(cx, |s, cx| s.set_value(max_r, window, cx));
        self.edit_wake_fresh_input.update(cx, |s, cx| s.set_value(wake_fresh, window, cx));
        self.wd_empty_streak_input.update(cx, |s, cx| s.set_value(empty_st, window, cx));
        self.wd_reflect_every_input.update(cx, |s, cx| s.set_value(refl_n, window, cx));
        let wd = &inst["watchdog"];
        let b_tok = wd["daily_token_limit"]
            .as_u64()
            .map(|v| v.to_string())
            .unwrap_or_else(|| "0".into());
        let b_cost = wd["daily_cost_limit_usd"]
            .as_f64()
            .map(|v| format!("{v:.2}"))
            .unwrap_or_else(|| "0".into());
        let b_warn = wd["budget_warn_pct"].as_u64().unwrap_or(70).to_string();
        let b_spike = wd["round_token_spike_limit"]
            .as_u64()
            .map(|v| v.to_string())
            .unwrap_or_else(|| "0".into());
        self.room_budget_pause_on_limit = wd["budget_pause_on_limit"].as_bool().unwrap_or(true);
        self.room_budget_tokens_input
            .update(cx, |s, cx| s.set_value(b_tok, window, cx));
        self.room_budget_cost_input
            .update(cx, |s, cx| s.set_value(b_cost, window, cx));
        self.room_budget_warn_input
            .update(cx, |s, cx| s.set_value(b_warn, window, cx));
        self.room_budget_spike_input
            .update(cx, |s, cx| s.set_value(b_spike, window, cx));
    }

    pub fn rebuild_create_dynamic_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.create_dynamic_inputs.clear();
        self.create_input_order.clear();
        self.create_selected_preset_id.clear();
        if let Some(card) = self.catalog_cards.get(self.create_card_idx).cloned() {
            if let Some(arr) = card["inputs"].as_array() {
                for inp in arr {
                    let key = inp["key"].as_str().unwrap_or("").to_owned();
                    let def = inp["default"].as_str().unwrap_or("").to_owned();
                    if !key.is_empty() {
                        let ent = cx.new(|cx| InputState::new(window, cx).default_value(def));
                        self.create_input_order.push(key.clone());
                        self.create_dynamic_inputs.insert(key, ent);
                    }
                }
            }
        }
    }

    /// 新建房间弹窗一键套用场景预设（自动填名与入参）。
    pub fn apply_preset_to_create(&mut self, preset: &Value, window: &mut Window, cx: &mut Context<Self>) {
        let pid = preset["id"].as_str().unwrap_or("").to_owned();
        let pname = preset["name"].as_str().unwrap_or("").to_owned();
        self.create_selected_preset_id = pid;
        if self.create_name_input.read(cx).value().trim().is_empty() && !pname.is_empty() {
            self.create_name_input
                .update(cx, |s, cx| s.set_value(pname.clone(), window, cx));
        }
        if let Some(obj) = preset["inputs"].as_object() {
            for (k, v) in obj {
                let val_str = v
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| v.to_string().trim_matches('"').to_owned());
                if let Some(ent) = self.create_dynamic_inputs.get(k) {
                    ent.update(cx, |s, cx| s.set_value(val_str, window, cx));
                }
            }
        }
        if let Some(sa) = preset["stop_after"].as_str().filter(|s| !s.is_empty()) {
            self.set_toast(format!("已套用预设「{pname}」（含提前止步点：{sa}）"), cx);
        } else {
            self.set_toast(format!("已套用预设「{pname}」到新建房间参数"), cx);
        }
    }

    /// 房内顶栏 / 设置页一键套用场景预设；`save_immediately` 为真时立刻热更新到下轮。
    pub fn apply_preset_to_room(
        &mut self,
        preset: &Value,
        save_immediately: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pname = preset["name"].as_str().unwrap_or("预设").to_owned();
        if let Some(obj) = preset["inputs"].as_object() {
            for (k, v) in obj {
                let val_str = v
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| v.to_string().trim_matches('"').to_owned());
                if let Some(ent) = self.hot_inputs.get(k) {
                    ent.update(cx, |s, cx| s.set_value(val_str, window, cx));
                }
            }
        }
        self.room_preset_popover_open = false;
        if save_immediately {
            self.save_hot_inputs(cx);
            self.set_toast(format!("已切换场景预设「{pname}」，下轮自动生效"), cx);
        } else {
            self.set_toast(format!("已填入预设「{pname}」参数，点『保存下轮参数』生效"), cx);
        }
    }

    /// 实时更新管家高危确认策略并持久化到后端引擎配置。
    pub fn set_confirm_policy(&mut self, next_policy: &'static str, cx: &mut Context<Self>) {
        self.confirm_policy = next_policy.into();
        let bridge = self.bridge.clone();
        let mut cfg = self
            .steward_engine
            .as_ref()
            .and_then(|e| e["config"].as_object())
            .cloned()
            .unwrap_or_default();
        cfg.insert("confirm_policy".into(), json!(next_policy));
        let lbl = if next_policy == "confirm_all" {
            "全量确认（所有操作先出确认卡）"
        } else {
            "高危确认（推荐，低风险直执行）"
        };
        self.set_toast(format!("已切换确认策略：{lbl}"), cx);
        cx.spawn(async move |this, cx| {
            let _ = bridge
                .call(RuntimeBridge::req_steward_engine_save(Value::Object(cfg)))
                .await;
            if let Ok(eng) = bridge.call(RuntimeBridge::req_steward_engine_get()).await {
                let _ = this.update(cx, |this, cx| {
                    this.steward_engine = Some(eng);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn load_room_materials(&mut self, cx: &mut Context<Self>) {
        let Some(detail) = &self.current_detail else {
            return;
        };
        let card_id = detail["instance"]["card_id"].as_str().unwrap_or("").to_owned();
        if card_id.is_empty() {
            return;
        }
        let wanted_vid = self.selected_vault_id.clone();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let sum_res = bridge
                .call(RuntimeBridge::req_runtime_vault_list(&card_id, None))
                .await;
            let summaries = match sum_res {
                Ok(v) if check_ok_payload(&v).is_ok() => {
                    v["vaults"].as_array().cloned().unwrap_or_default()
                }
                Ok(v) => {
                    let msg = check_ok_payload(&v).err().unwrap_or_default();
                    let _ = this.update(cx, |this, cx| {
                        this.action_error = Some(format!("加载素材仓清单失败: {msg}"));
                        cx.notify();
                    });
                    return;
                }
                Err(e) => {
                    let _ = this.update(cx, |this, cx| {
                        this.action_error = Some(format!("加载素材仓清单失败: {e}"));
                        cx.notify();
                    });
                    return;
                }
            };
            let target_vid = wanted_vid
                .filter(|vid| summaries.iter().any(|x| x["id"].as_str() == Some(vid.as_str())))
                .or_else(|| {
                    summaries
                        .first()
                        .and_then(|x| x["id"].as_str())
                        .map(str::to_owned)
                });
            let detail_res = if let Some(ref vid) = target_vid {
                Some(
                    bridge
                        .call(RuntimeBridge::req_runtime_vault_list(&card_id, Some(vid)))
                        .await,
                )
            } else {
                None
            };
            let _ = this.update(cx, |this, cx| {
                this.vault_summaries = summaries;
                this.selected_vault_id = target_vid;
                if let Some(dres) = detail_res {
                    match dres {
                        Ok(dv) => {
                            if let Err(err) = check_ok_payload(&dv) {
                                this.action_error = Some(format!("读取素材仓失败: {err}"));
                                this.vault_detail = None;
                            } else {
                                if let Some(af) = dv.get("active_file").filter(|x| x.is_object()) {
                                    let rel = af["rel_path"].as_str().unwrap_or("").to_owned();
                                    let content = af["content"].as_str().unwrap_or("").to_owned();
                                    if !rel.is_empty() {
                                        this.vault_read_content = Some((rel, content));
                                    }
                                }
                                this.vault_detail = Some(dv);
                            }
                        }
                        Err(e) => {
                            this.action_error = Some(format!("读取素材仓失败: {e}"));
                            this.vault_detail = None;
                        }
                    }
                } else {
                    this.vault_detail = None;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_toggle_pause(&mut self, instance_id: String, currently_paused: bool, cx: &mut Context<Self>) {
        let action = if currently_paused { "resume" } else { "pause" };
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(RuntimeBridge::req_instance_toggle(&instance_id, action))
                .await;
            let list = bridge.call(RuntimeBridge::req_instance_list()).await.ok();
            let detail = bridge.call(RuntimeBridge::req_instance_detail(&instance_id)).await.ok();
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(_) => {
                        this.set_toast(
                            if currently_paused {
                                "已恢复实例值班巡航"
                            } else {
                                "已暂停实例自动巡航"
                            },
                            cx,
                        );
                    }
                    Err(e) => this.action_error = Some(format!("切换状态失败: {e}")),
                }
                if let Some(l) = list {
                    this.instances = l["instances"].as_array().cloned().unwrap_or_default();
                }
                if this.selected_instance_id.as_deref() == Some(instance_id.as_str()) {
                    if let Some(d) = detail {
                        this.current_detail = Some(d);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_wake_now(&mut self, instance_id: String, cx: &mut Context<Self>) {
        let bridge = self.bridge.clone();
        self.live_running_instance = Some(instance_id.clone());
        let now = now_epoch_secs();
        self.live_started_at = Some(now);
        self.live_tick_epoch = now;
        self.live_step_states.clear();
        self.live_step_order.clear();
        self.set_toast("已触发立即执行一轮…", cx);
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(RuntimeBridge::req_instance_wake(&instance_id, "manual_wake"))
                .await;
            let list = bridge.call(RuntimeBridge::req_instance_list()).await.ok();
            let supply = bridge.call(RuntimeBridge::req_runtime_supply_chain()).await.ok();
            let detail = bridge.call(RuntimeBridge::req_instance_detail(&instance_id)).await.ok();
            let _ = this.update(cx, |this, cx| {
                this.live_running_instance = None;
                this.live_started_at = None;
                match res {
                    Ok(_) => this.set_toast("手动触发轮次执行完成", cx),
                    Err(e) => this.action_error = Some(format!("执行失败: {e}")),
                }
                if let Some(l) = list {
                    this.instances = l["instances"].as_array().cloned().unwrap_or_default();
                }
                if let Some(sc) = supply {
                    this.supply_chain = sc;
                }
                if this.selected_instance_id.as_deref() == Some(instance_id.as_str()) {
                    if let Some(d) = detail {
                        this.current_detail = Some(d);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_resolve_missed(&mut self, decision: &'static str, cx: &mut Context<Self>) {
        let Some(iid) = self.selected_instance_id.clone() else {
            return;
        };
        let bridge = self.bridge.clone();
        self.set_toast(
            if decision == "catch_up_once" {
                "正在补跑一轮…"
            } else {
                "已跳过漏跑并恢复定时…"
            },
            cx,
        );
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(RuntimeBridge::req_instance_resolve_missed(&iid, decision))
                .await;
            let detail = bridge.call(RuntimeBridge::req_instance_detail(&iid)).await.ok();
            let _ = this.update(cx, |this, cx| {
                if let Err(e) = res {
                    this.action_error = Some(format!("处理漏跑失败: {e}"));
                }
                if let Some(d) = detail {
                    this.current_detail = Some(d);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_reflection(&mut self, cx: &mut Context<Self>) {
        let Some(iid) = self.selected_instance_id.clone() else {
            return;
        };
        let bridge = self.bridge.clone();
        self.prefs.runtime_steward_open = true;
        self.save_prefs();
        self.set_toast("正在生成周期复盘洞察…", cx);
        cx.spawn(async move |this, cx| {
            let res = bridge.call(RuntimeBridge::req_instance_run_reflection(&iid)).await;
            let detail = bridge.call(RuntimeBridge::req_instance_detail(&iid)).await.ok();
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(ref v) => {
                        let has_prop = v["proposal"].is_object() || v["pending_proposal"].is_object();
                        this.set_toast(
                            if has_prop {
                                "周期复盘完成并生成了待确认优化提案，请在左侧管家查看"
                            } else {
                                "周期复盘已更新，已在左侧管家展开"
                            },
                            cx,
                        );
                    }
                    Err(e) => this.action_error = Some(format!("复盘失败: {e}")),
                }
                if let Some(d) = detail {
                    this.current_detail = Some(d);
                }
                this.scroll_steward_to_bottom();
                cx.notify();
            });
        })
        .detach();
    }

    /// 打开右侧本房 AI 管家并预填精准修改指令（用户只需用嘴/打字补充，绝不手填参数表单）。
    pub fn open_steward_with_prompt(
        &mut self,
        prompt: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prefs.runtime_steward_open = true;
        self.save_prefs();
        self.steward_chat_input
            .update(cx, |s, cx| s.set_value(prompt, window, cx));
        self.scroll_steward_to_bottom();
        self.set_toast("已在右侧本房管家预填指令，确认后回车即可执行", cx);
        cx.notify();
    }

    /// 打开全局总控 AI 并预填运维指令。
    pub fn open_fleet_with_prompt(
        &mut self,
        prompt: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_modal = RuntimeModal::None;
        self.page = RuntimePage::Dashboard;
        self.prefs.runtime_fleet_open = true;
        self.save_prefs();
        self.fleet_chat_input
            .update(cx, |s, cx| s.set_value(prompt, window, cx));
        self.scroll_fleet_to_bottom();
        self.set_toast("已在总控 AI 预填运维指令，确认后回车即可执行", cx);
        cx.notify();
    }

    /// 零手输一键套用排程档位并立即保存。
    pub fn apply_quick_schedule(
        &mut self,
        kind: &str,
        interval_secs: Option<u64>,
        daily_time: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit_trigger_kind = kind.to_owned();
        if let Some(secs) = interval_secs {
            self.edit_interval_input
                .update(cx, |s, cx| s.set_value(secs.to_string(), window, cx));
        }
        if let Some(dt) = daily_time {
            self.edit_daily_input
                .update(cx, |s, cx| s.set_value(dt.to_owned(), window, cx));
        }
        self.save_trigger_settings(cx);
    }

    /// 从异常轮次一键唤醒管家进行针对性诊断。
    pub fn ask_steward_diagnose_round(
        &mut self,
        round_id: String,
        err_code: String,
        err_msg: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prefs.runtime_steward_open = true;
        self.save_prefs();
        let prompt = format!(
            "请帮我诊断轮次 {round_id} 的异常原因并给出修复方案（错误码：{err_code}；详情：{err_msg}）。"
        );
        self.send_steward_message(Some(prompt), window, cx);
    }

    pub fn send_steward_message(&mut self, override_msg: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(iid) = self.selected_instance_id.clone() else {
            return;
        };
        let text = override_msg.unwrap_or_else(|| self.steward_chat_input.read(cx).value().to_string());
        let trimmed = text.trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        self.steward_chat_input.update(cx, |s, cx| s.set_value("", window, cx));
        let bridge = self.bridge.clone();
        let policy = self.confirm_policy.clone();
        self.busy_label = Some("专属管家思考中…".into());
        self.scroll_steward_to_bottom();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = bridge.call(RuntimeBridge::req_steward_ask(&iid, &trimmed, &policy)).await;
            let detail = bridge.call(RuntimeBridge::req_instance_detail(&iid)).await.ok();
            let _ = this.update(cx, |this, cx| {
                this.busy_label = None;
                match res {
                    Ok(ref v) => {
                        if let Err(err) = check_ok_payload(v) {
                            this.action_error = Some(format!("管家响应异常: {err}"));
                        } else {
                            this.action_error = None;
                        }
                    }
                    Err(e) => {
                        this.action_error = Some(format!("管家响应失败: {e}"));
                    }
                }
                if let Some(d) = detail {
                    this.current_detail = Some(d);
                }
                this.scroll_steward_to_bottom();
                cx.notify();
            });
        })
        .detach();
    }

    pub fn send_fleet_message(&mut self, override_msg: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let text = override_msg.unwrap_or_else(|| self.fleet_chat_input.read(cx).value().to_string());
        let trimmed = text.trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        self.fleet_chat_input.update(cx, |s, cx| s.set_value("", window, cx));
        let bridge = self.bridge.clone();
        let policy = self.confirm_policy.clone();
        self.busy_label = Some("全局总控 AI 思考中…".into());
        self.scroll_fleet_to_bottom();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = bridge.call(RuntimeBridge::req_fleet_ask(&trimmed, &policy)).await;
            let fleet = bridge.call(RuntimeBridge::req_fleet_overview()).await.ok();
            let list = bridge.call(RuntimeBridge::req_instance_list()).await.ok();
            let _ = this.update(cx, |this, cx| {
                this.busy_label = None;
                match res {
                    Ok(ref v) => {
                        if let Err(err) = check_ok_payload(v) {
                            this.action_error = Some(format!("总控 AI 异常: {err}"));
                        } else {
                            this.action_error = None;
                        }
                    }
                    Err(e) => {
                        this.action_error = Some(format!("总控 AI 失败: {e}"));
                    }
                }
                if let Some(f) = fleet {
                    this.fleet_overview = f;
                }
                if let Some(l) = list {
                    this.instances = l["instances"].as_array().cloned().unwrap_or_default();
                }
                this.scroll_fleet_to_bottom();
                cx.notify();
            });
        })
        .detach();
    }

    pub fn decide_proposal(&mut self, scope: &'static str, proposal_id: String, decision: &'static str, cx: &mut Context<Self>) {
        if proposal_id.trim().is_empty() {
            self.set_error("提案编号为空，无法执行确认", cx);
            return;
        }
        let norm_decision = if decision == "approve" { "confirm" } else { decision };
        let iid = if scope == "instance" {
            self.selected_instance_id.clone()
        } else {
            None
        };
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(RuntimeBridge::req_steward_confirm_proposal(
                    scope,
                    iid.as_deref(),
                    &proposal_id,
                    norm_decision,
                ))
                .await;
            let detail = if let Some(ref id) = iid {
                bridge.call(RuntimeBridge::req_instance_detail(id)).await.ok()
            } else {
                None
            };
            let fleet = bridge.call(RuntimeBridge::req_fleet_overview()).await.ok();
            let list = bridge.call(RuntimeBridge::req_instance_list()).await.ok();
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(ref v) => {
                        if let Err(err) = check_ok_payload(v) {
                            this.action_error = Some(format!("提案确认被拦截: {err}"));
                        } else {
                            this.set_toast(
                                if norm_decision == "confirm" {
                                    "已批准并执行管家提案"
                                } else {
                                    "已拒绝管家提案"
                                },
                                cx,
                            );
                        }
                    }
                    Err(e) => {
                        this.action_error = Some(format!("提案确认失败: {e}"));
                    }
                }
                if let Some(d) = detail {
                    this.current_detail = Some(d);
                }
                if let Some(f) = fleet {
                    this.fleet_overview = f;
                }
                if let Some(l) = list {
                    this.instances = l["instances"].as_array().cloned().unwrap_or_default();
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn ack_briefing(&mut self, cx: &mut Context<Self>) {
        let Some(iid) = self.selected_instance_id.clone() else {
            return;
        };
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let _ = bridge.call(RuntimeBridge::req_steward_ack_briefing(&iid)).await;
            let detail = bridge.call(RuntimeBridge::req_instance_detail(&iid)).await.ok();
            let _ = this.update(cx, |this, cx| {
                if let Some(d) = detail {
                    this.current_detail = Some(d);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn save_hot_inputs(&mut self, cx: &mut Context<Self>) {
        let Some(iid) = self.selected_instance_id.clone() else {
            return;
        };
        let mut map = Map::new();
        for (k, ent) in &self.hot_inputs {
            map.insert(k.clone(), Value::String(ent.read(cx).value().to_string()));
        }
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(RuntimeBridge::req_instance_update_inputs(&iid, Value::Object(map)))
                .await;
            let detail = bridge.call(RuntimeBridge::req_instance_detail(&iid)).await.ok();
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(_) => this.set_toast("已保存参数热更新，下一轮自动生效", cx),
                    Err(e) => this.action_error = Some(format!("保存下轮参数失败: {e}")),
                }
                if let Some(d) = detail {
                    this.current_detail = Some(d);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn save_trigger_settings(&mut self, cx: &mut Context<Self>) {
        let Some(iid) = self.selected_instance_id.clone() else {
            return;
        };
        let interval_secs = self.edit_interval_input.read(cx).value().trim().parse::<u64>().ok();
        let daily_time = self.edit_daily_input.read(cx).value().trim().to_owned();
        let run_hours = self.edit_run_hours_input.read(cx).value().trim().parse::<f64>().unwrap_or(0.0);
        let run_for_secs = (run_hours * 3600.0).round().max(0.0) as u64;
        let max_rounds = self.edit_max_rounds_input.read(cx).value().trim().parse::<u64>().unwrap_or(0);
        let wake_fresh = self.edit_wake_fresh_input.read(cx).value().trim().parse::<u64>().unwrap_or(0);

        let body = json!({
            "instance_id": iid,
            "trigger_kind": self.edit_trigger_kind,
            "interval_secs": if self.edit_trigger_kind == "interval" { interval_secs } else { None },
            "daily_time": if self.edit_trigger_kind == "daily_at" { Some(daily_time) } else { None },
            "tz_offset_mins": local_tz_offset_mins(),
            "run_for_secs": run_for_secs,
            "max_rounds": max_rounds,
            "on_complete_wake_instance_id": self.edit_wake_target,
            "auto_wake_on_fresh_count": wake_fresh,
        });
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge.call(RuntimeBridge::req_instance_update_trigger(body)).await;
            let detail = bridge.call(RuntimeBridge::req_instance_detail(&iid)).await.ok();
            let list = bridge.call(RuntimeBridge::req_instance_list()).await.ok();
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(_) => this.set_toast("运行排程与跨房联动已更新", cx),
                    Err(e) => this.action_error = Some(format!("更新排程失败: {e}")),
                }
                if let Some(d) = detail {
                    this.current_detail = Some(d);
                }
                if let Some(l) = list {
                    this.instances = l["instances"].as_array().cloned().unwrap_or_default();
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn save_watchdog_settings(&mut self, cx: &mut Context<Self>) {
        let Some(iid) = self.selected_instance_id.clone() else {
            return;
        };
        let empty_streak = self.wd_empty_streak_input.read(cx).value().trim().parse::<u32>().unwrap_or(2);
        let reflect_every = self.wd_reflect_every_input.read(cx).value().trim().parse::<u32>().unwrap_or(10);
        let body = json!({
            "instance_id": iid,
            "enabled": self.wd_enabled,
            "empty_output_streak_threshold": empty_streak,
            "reflect_every_n_rounds": reflect_every,
        });
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge.call(RuntimeBridge::req_instance_update_watchdog(body)).await;
            let detail = bridge.call(RuntimeBridge::req_instance_detail(&iid)).await.ok();
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(_) => this.set_toast("看门狗哨兵配置已保存", cx),
                    Err(e) => this.action_error = Some(format!("保存看门狗失败: {e}")),
                }
                if let Some(d) = detail {
                    this.current_detail = Some(d);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn delete_current_instance(&mut self, cx: &mut Context<Self>) {
        let Some(iid) = self.selected_instance_id.clone() else {
            return;
        };
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge.call(RuntimeBridge::req_instance_delete(&iid)).await;
            let list = bridge.call(RuntimeBridge::req_instance_list()).await.ok();
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(_) => {
                        this.page = RuntimePage::Dashboard;
                        this.selected_instance_id = None;
                        this.current_detail = None;
                        this.delete_confirm_armed = false;
                        this.set_toast("已删除实例房间", cx);
                    }
                    Err(e) => this.action_error = Some(format!("删除实例失败: {e}")),
                }
                if let Some(l) = list {
                    this.instances = l["instances"].as_array().cloned().unwrap_or_default();
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn submit_create_instance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.catalog_cards.get(self.create_card_idx).cloned() else {
            self.set_error("未选择有效卡带", cx);
            return;
        };
        let card_id = card["id"].as_str().unwrap_or("").to_owned();
        let name = self.create_name_input.read(cx).value().trim().to_owned();
        if name.is_empty() {
            self.set_error("请填写房间名称", cx);
            return;
        }
        let mut inputs = Map::new();
        for (k, ent) in &self.create_dynamic_inputs {
            inputs.insert(k.clone(), Value::String(ent.read(cx).value().to_string()));
        }
        let interval_secs = self.create_interval_input.read(cx).value().trim().parse::<u64>().ok();
        let daily_time = self.create_daily_input.read(cx).value().trim().to_owned();
        let missed = self.create_missed_input.read(cx).value().trim().parse::<u32>().ok();
        let run_hours = self.create_run_hours_input.read(cx).value().trim().parse::<f64>().unwrap_or(0.0);
        let run_for_secs = if run_hours > 0.0 {
            Some((run_hours * 3600.0).round() as u64)
        } else {
            None
        };
        let max_rounds = self
            .create_max_rounds_input
            .read(cx)
            .value()
            .trim()
            .parse::<u64>()
            .ok()
            .filter(|&n| n > 0);
        let wake_target = if self.create_wake_target.trim().is_empty() {
            None
        } else {
            Some(self.create_wake_target.clone())
        };

        let body = json!({
            "op": "instance_create",
            "card_id": card_id,
            "name": name,
            "trigger_kind": self.create_trigger_kind,
            "interval_secs": if self.create_trigger_kind == "interval" { interval_secs } else { None },
            "daily_time": if self.create_trigger_kind == "daily_at" { Some(daily_time) } else { None },
            "tz_offset_mins": local_tz_offset_mins(),
            "inputs": Value::Object(inputs),
            "missed_ask_threshold": missed,
            "run_for_secs": run_for_secs,
            "max_rounds": max_rounds,
            "on_complete_wake_instance_id": wake_target,
        });

        let bridge = self.bridge.clone();
        self.busy_label = Some("正在创建产线房间…".into());
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let res = bridge.call(RuntimeBridge::req_instance_create(body)).await;
            let list = bridge.call(RuntimeBridge::req_instance_list()).await.ok();
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy_label = None;
                if let Some(l) = list {
                    this.instances = l["instances"].as_array().cloned().unwrap_or_default();
                }
                match res {
                    Ok(created) => {
                        if let Err(err) = check_ok_payload(&created) {
                            this.set_error(format!("创建失败: {err}"), cx);
                            return;
                        }
                        this.active_modal = RuntimeModal::None;
                        this.set_toast("已创建并进入产线房间", cx);
                        if let Some(new_id) = created["instance"]["id"].as_str() {
                            this.open_instance_room(new_id.to_owned(), window, cx);
                        }
                    }
                    Err(e) => this.set_error(format!("创建失败: {e}"), cx),
                }
            });
        })
        .detach();
    }

    pub fn open_env_health_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_env_health_modal_with_note(None, window, cx);
    }

    fn open_env_health_modal_with_note(
        &mut self,
        keep_note: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_modal = RuntimeModal::EnvHealth;
        self.env_status_note = keep_note.or_else(|| Some("正在检测本机环境与密钥…".into()));
        cx.notify();

        let bridge = self.bridge.clone();
        cx.spawn_in(window, async move |this, cx| {
            let res = bridge.call(RuntimeBridge::req_runtime_env_health()).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Ok(v) = res {
                    this.env_key_inputs.clear();
                    if let Some(arr) = v["keys"].as_array() {
                        for k in arr {
                            let id = k["id"].as_str().unwrap_or("").to_owned();
                            if !id.is_empty() {
                                let ent = cx.new(|cx| {
                                    InputState::new(window, cx)
                                        .masked(true)
                                        .placeholder("留空不修改，填入新密钥保存")
                                });
                                this.env_key_inputs.insert(id, ent);
                            }
                        }
                    }
                    this.env_health = Some(v);
                    if this.env_status_note.as_deref() == Some("正在检测本机环境与密钥…") {
                        this.env_status_note = None;
                    }
                } else if let Err(e) = res {
                    this.env_status_note = Some(format!("环境体检失败: {e}"));
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn save_env_keys(&mut self, clear_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let mut patch = Map::new();
        if let Some(cid) = clear_id {
            patch.insert(format!("clear_{cid}"), Value::Bool(true));
        } else {
            for (id, ent) in &self.env_key_inputs {
                let val = ent.read(cx).value().trim().to_owned();
                if !val.is_empty() {
                    patch.insert(id.clone(), Value::String(val));
                }
            }
        }
        if patch.is_empty() {
            self.env_status_note = Some("未输入新密钥，无需变更".into());
            cx.notify();
            return;
        }
        self.env_status_note = Some("正在写入密钥并重新检测…".into());
        cx.notify();
        let bridge = self.bridge.clone();
        cx.spawn_in(window, async move |this, cx| {
            let res = bridge
                .call(RuntimeBridge::req_runtime_env_save_keys(Value::Object(patch)))
                .await;
            let eng_res = bridge.call(RuntimeBridge::req_steward_engine_get()).await.ok();
            let _ = this.update_in(cx, |this, window, cx| {
                if let Some(eng) = eng_res {
                    this.steward_engine = Some(eng);
                }
                match res {
                    Ok(ref v) => {
                        if let Err(err) = check_ok_payload(v) {
                            this.env_status_note = Some(format!("保存密钥被拒绝: {err}"));
                        } else {
                            this.set_toast("密钥已写入本机环境与 local.env 并生效", cx);
                            this.open_env_health_modal_with_note(
                                Some("✓ 密钥已写入本机环境与 local.env 并同步管家引擎".into()),
                                window,
                                cx,
                            );
                        }
                    }
                    Err(e) => {
                        this.env_status_note = Some(format!("保存密钥失败: {e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_steward_engine_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active_modal = RuntimeModal::StewardEngine;
        self.se_test_note = None;
        cx.notify();

        let bridge = self.bridge.clone();
        cx.spawn_in(window, async move |this, cx| {
            let res = bridge.call(RuntimeBridge::req_steward_engine_get()).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Ok(v) = res {
                    let cfg = &v["config"];
                    this.se_mode = cfg["mode"].as_str().unwrap_or("api_direct").to_owned();
                    this.se_protocol = cfg["protocol"].as_str().unwrap_or("openai_chat").to_owned();
                    this.se_agent_driver_id = cfg["agent_driver_id"]
                        .as_str()
                        .unwrap_or("antigravity")
                        .to_owned();
                    this.se_custom_protocol = cfg["custom_driver_protocol"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .unwrap_or("acp")
                        .to_owned();
                    if let Some(cp) = cfg["confirm_policy"].as_str() {
                        this.confirm_policy = cp.to_owned();
                    }
                    let prov = cfg["provider"].as_str().unwrap_or("deepseek").to_owned();
                    let url = cfg["base_url"].as_str().unwrap_or("").to_owned();
                    let model = cfg["model"].as_str().unwrap_or("deepseek-chat").to_owned();
                    let timeout = cfg["timeout_secs"].as_u64().unwrap_or(45).to_string();
                    let custom_cmd = cfg["custom_driver_command"].as_str().unwrap_or("").to_owned();
                    let custom_args = cfg["custom_driver_args"]
                        .as_array()
                        .map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" "))
                        .unwrap_or_default();
                    this.se_provider_input.update(cx, |s, cx| s.set_value(prov, window, cx));
                    this.se_base_url_input.update(cx, |s, cx| s.set_value(url, window, cx));
                    this.se_model_input.update(cx, |s, cx| s.set_value(model, window, cx));
                    this.se_timeout_input.update(cx, |s, cx| s.set_value(timeout, window, cx));
                    this.se_custom_cmd_input.update(cx, |s, cx| s.set_value(custom_cmd, window, cx));
                    this.se_custom_args_input.update(cx, |s, cx| s.set_value(custom_args, window, cx));
                    this.steward_engine = Some(v);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn build_steward_engine_payload(&self, cx: &Context<Self>) -> Value {
        let mut cfg = Map::new();
        cfg.insert("mode".into(), json!(self.se_mode));
        cfg.insert("provider".into(), json!(self.se_provider_input.read(cx).value().trim()));
        cfg.insert("protocol".into(), json!(self.se_protocol));
        cfg.insert("base_url".into(), json!(self.se_base_url_input.read(cx).value().trim()));
        cfg.insert("model".into(), json!(self.se_model_input.read(cx).value().trim()));
        cfg.insert("confirm_policy".into(), json!(self.confirm_policy));
        let timeout = self.se_timeout_input.read(cx).value().trim().parse::<u64>().unwrap_or(45);
        cfg.insert("timeout_secs".into(), json!(timeout));
        cfg.insert("agent_driver_id".into(), json!(self.se_agent_driver_id));
        cfg.insert("custom_driver_command".into(), json!(self.se_custom_cmd_input.read(cx).value().trim()));
        let custom_args: Vec<String> = self
            .se_custom_args_input
            .read(cx)
            .value()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        cfg.insert("custom_driver_args".into(), json!(custom_args));
        cfg.insert("custom_driver_protocol".into(), json!(self.se_custom_protocol));
        let key = self.se_api_key_input.read(cx).value().trim().to_owned();
        if !key.is_empty() {
            cfg.insert("api_key".into(), json!(key));
        }
        let skey = self.se_search_key_input.read(cx).value().trim().to_owned();
        if !skey.is_empty() {
            cfg.insert("search_api_key".into(), json!(skey));
        }
        Value::Object(cfg)
    }

    pub fn save_steward_engine(&mut self, cx: &mut Context<Self>) {
        let payload = self.build_steward_engine_payload(cx);
        let bridge = self.bridge.clone();
        self.se_test_note = Some("正在保存引擎配置…".into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = bridge.call(RuntimeBridge::req_steward_engine_save(payload)).await;
            let eng = bridge.call(RuntimeBridge::req_steward_engine_get()).await.ok();
            let _ = this.update(cx, |this, cx| {
                if let Some(e) = eng {
                    this.steward_engine = Some(e);
                }
                match res {
                    Ok(ref v) => {
                        if let Err(err) = check_ok_payload(v) {
                            this.se_test_note = Some(format!("保存被拒绝: {err}"));
                        } else {
                            this.se_test_note = Some("✓ 管家引擎配置已保存并生效".into());
                            this.set_toast("管家 AI 引擎配置已更新", cx);
                        }
                    }
                    Err(e) => this.se_test_note = Some(format!("保存失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn test_steward_engine(&mut self, cx: &mut Context<Self>) {
        // 先保存当前草稿表单再测连通性（对齐 WebView runtime.js:1351）
        let payload = self.build_steward_engine_payload(cx);
        let bridge = self.bridge.clone();
        self.se_test_note = Some("正在保存草稿并测试连通性…".into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let _ = bridge.call(RuntimeBridge::req_steward_engine_save(payload)).await;
            let res = bridge.call(RuntimeBridge::req_steward_engine_test()).await;
            let eng = bridge.call(RuntimeBridge::req_steward_engine_get()).await.ok();
            let _ = this.update(cx, |this, cx| {
                if let Some(e) = eng {
                    this.steward_engine = Some(e);
                }
                this.se_test_note = Some(match res {
                    Ok(v) if v["ok"].as_bool() == Some(true) => {
                        let msg = v["message"]
                            .as_str()
                            .or_else(|| v["summary"].as_str())
                            .unwrap_or("模型响应正常");
                        format!("✓ 连通成功 · {msg}")
                    }
                    Ok(v) => {
                        let msg = v["message"]
                            .as_str()
                            .or_else(|| v["error"].as_str())
                            .or_else(|| v["error"]["message"].as_str())
                            .unwrap_or("请检查 API Key、驱动或网络");
                        format!("⚠ 连通失败 · {msg}")
                    }
                    Err(e) => format!("⚠ 连通失败 · {e}"),
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub fn preview_input_material(&mut self, input_key: String, value: String, cx: &mut Context<Self>) {
        let Some(detail) = &self.current_detail else {
            return;
        };
        let card_id = detail["instance"]["card_id"].as_str().unwrap_or("").to_owned();
        self.preview_input_material_for_card(card_id, input_key, value, false, cx);
    }

    pub fn preview_input_material_for_card(
        &mut self,
        card_id: String,
        input_key: String,
        value: String,
        for_create: bool,
        cx: &mut Context<Self>,
    ) {
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(RuntimeBridge::req_runtime_input_preview(&card_id, &input_key, &value))
                .await;
            let _ = this.update(cx, |this, cx| match res {
                Ok(v) => {
                    if let Err(err) = check_ok_payload(&v) {
                        this.set_error(format!("原料快览失败: {err}"), cx);
                        return;
                    }
                    let available_files = v["available_files"].as_array().cloned().unwrap_or_default();
                    let active_rel = v["matched_file"]["rel_path"]
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_default();
                    let content = v["matched_file"]["content"]
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| {
                            if available_files.is_empty() {
                                serde_json::to_string_pretty(&v).unwrap_or_default()
                            } else {
                                "点击左侧文件即可预览内容，并可一键回填到表单参数。".into()
                            }
                        });
                    let datastore_summary = v["datastore_hint"].as_object().map(|dh| {
                        let probe = &dh["probe"];
                        format!(
                            "关联数据仓：{} · 总记录 {} · 待播 {} · 24h鲜活 {} · 置顶 {}",
                            dh.get("title").and_then(Value::as_str).unwrap_or("datastore"),
                            probe["main_rows"].as_u64().unwrap_or(0),
                            probe["unbroadcast_count"].as_u64().unwrap_or(0),
                            probe["fresh_24h_unbroadcast"].as_u64().unwrap_or(0),
                            probe["pinned_count"].as_u64().unwrap_or(0),
                        )
                    });
                    this.active_modal = RuntimeModal::MaterialPreview {
                        card_id: card_id.clone(),
                        input_key: input_key.clone(),
                        for_create,
                        title: format!("原料快览与文件选用 · {input_key}"),
                        subtitle: value.clone(),
                        active_rel,
                        content,
                        datastore_summary,
                        available_files,
                    };
                    cx.notify();
                }
                Err(e) => this.set_error(format!("原料快览失败: {e}"), cx),
            });
        })
        .detach();
    }

    pub fn load_material_preview_file(&mut self, card_id: String, rel_path: String, cx: &mut Context<Self>) {
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(RuntimeBridge::req_runtime_vault_read(&card_id, None, &rel_path))
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(v) = res {
                    if let Err(err) = check_ok_payload(&v) {
                        this.set_error(format!("读取文件失败: {err}"), cx);
                        return;
                    }
                    let txt = v["content"]
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| serde_json::to_string_pretty(&v).unwrap_or_default());
                    if let RuntimeModal::MaterialPreview {
                        active_rel,
                        content,
                        ..
                    } = &mut this.active_modal
                    {
                        *active_rel = rel_path;
                        *content = txt;
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn apply_material_preview_selection(
        &mut self,
        input_key: String,
        rel_path: String,
        for_create: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if for_create {
            if let Some(ent) = self.create_dynamic_inputs.get(&input_key) {
                ent.update(cx, |s, cx| s.set_value(rel_path.clone(), window, cx));
            }
            self.active_modal = RuntimeModal::CreateInstance;
        } else {
            if let Some(ent) = self.hot_inputs.get(&input_key) {
                ent.update(cx, |s, cx| s.set_value(rel_path.clone(), window, cx));
            }
            self.active_modal = RuntimeModal::None;
        }
        self.set_toast(format!("已将「{rel_path}」填入参数 {input_key}"), cx);
    }

    pub fn curate_vault_item(&mut self, vault_id: String, item_id: i64, flag: &'static str, cx: &mut Context<Self>) {
        let Some(detail) = &self.current_detail else {
            return;
        };
        let card_id = detail["instance"]["card_id"].as_str().unwrap_or("").to_owned();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(RuntimeBridge::req_runtime_vault_curate(&card_id, &vault_id, item_id, flag))
                .await;
            let sc = bridge.call(RuntimeBridge::req_runtime_supply_chain()).await.ok();
            let _ = this.update(cx, |this, cx| {
                if let Some(s) = sc {
                    this.supply_chain = s;
                }
                match res {
                    Ok(ref v) => {
                        if let Err(err) = check_ok_payload(v) {
                            this.action_error = Some(format!("策展标记失败: {err}"));
                        } else {
                            this.set_toast(format!("已更新策展标记为 {flag}"), cx);
                            this.load_room_materials(cx);
                        }
                    }
                    Err(e) => {
                        this.action_error = Some(format!("策展标记失败: {e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn read_vault_file(&mut self, vault_id: Option<String>, rel_path: String, cx: &mut Context<Self>) {
        let Some(detail) = &self.current_detail else {
            return;
        };
        let card_id = detail["instance"]["card_id"].as_str().unwrap_or("").to_owned();
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(RuntimeBridge::req_runtime_vault_read(
                    &card_id,
                    vault_id.as_deref(),
                    &rel_path,
                ))
                .await;
            let _ = this.update(cx, |this, cx| match res {
                Ok(v) => {
                    if let Err(err) = check_ok_payload(&v) {
                        this.set_error(format!("读取素材文件失败: {err}"), cx);
                        return;
                    }
                    let content = v["content"]
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| serde_json::to_string_pretty(&v).unwrap_or_default());
                    this.vault_read_content = Some((rel_path, content));
                    cx.notify();
                }
                Err(e) => this.set_error(format!("读取素材文件失败: {e}"), cx),
            });
        })
        .detach();
    }

    pub fn copy_to_clipboard(&mut self, text: String, label: &'static str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.set_toast(format!("已复制{label}到剪贴板"), cx);
    }

    pub fn switch_theme(&mut self, variant: CfThemeVariant, cx: &mut Context<Self>) {
        self.theme = variant;
        self.prefs.theme = variant.as_str().to_owned();
        self.save_prefs();
        apply_cf_theme(variant, cx);
        win_shell::sync_window_dark_titlebar("CartridgeFlow · 客户运行台", variant.is_dark());
        cx.notify();
    }

    fn handle_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if ev.keystroke.key == "escape" {
            if self.active_modal != RuntimeModal::None {
                self.active_modal = RuntimeModal::None;
                cx.notify();
            } else if self.instance_switcher_open || self.room_preset_popover_open {
                self.instance_switcher_open = false;
                self.room_preset_popover_open = false;
                cx.notify();
            }
        } else if ev.keystroke.modifiers.control && ev.keystroke.key.eq_ignore_ascii_case("b") {
            match self.page {
                RuntimePage::Dashboard => self.prefs.runtime_fleet_open = !self.prefs.runtime_fleet_open,
                RuntimePage::Room => self.prefs.runtime_steward_open = !self.prefs.runtime_steward_open,
            }
            self.save_prefs();
            cx.notify();
        }
    }
}

impl Render for RuntimeDeskApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let body = match self.page {
            RuntimePage::Dashboard => self.render_dashboard(window, cx),
            RuntimePage::Room => self.render_room(window, cx),
        };

        // ===== Figma Make Inset Frame Shell：#111114 框架 + 左栏 + 圆角内嵌画布 + 右侧可选浮动 AI 面板 =====
        let active_cnt = self
            .instances
            .iter()
            .filter(|i| i["status"].as_str() == Some("active"))
            .count();
        let cur_room_name = if self.page == RuntimePage::Room {
            self.current_detail
                .as_ref()
                .and_then(|d| d["instance"]["name"].as_str())
                .map(str::to_owned)
        } else {
            None
        };
        let ai_open = if self.page == RuntimePage::Room {
            self.prefs.runtime_steward_open
        } else {
            self.prefs.runtime_fleet_open
        };

        let frame_strip = div()
            .h(px(44.))
            .px(px(14.))
            .bg(c(p.rail))
            .h_flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.5))
                    .child(
                        div()
                            .id("frame-crumb-root")
                            .cursor_pointer()
                            .px(px(6.))
                            .py(px(3.))
                            .rounded(px(5.))
                            .font_medium()
                            .text_color(c(if cur_room_name.is_some() { p.ink_muted } else { p.ink }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.page = RuntimePage::Dashboard;
                                this.instance_switcher_open = false;
                                this.room_preset_popover_open = false;
                                this.refresh_dashboard(cx);
                            }))
                            .child(if cur_room_name.is_some() { "产线房间" } else { "运行总览" }),
                    )
                    .when_some(cur_room_name, |d, rname| {
                        d.child(crate::widgets::lucide_icon("chevron-right", 13.0, p.ink_muted))
                            .child(
                                div()
                                    .font_medium()
                                    .text_color(c(p.ink))
                                    .child(rname),
                            )
                    }),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        if let Some(run_iid) = self.live_running_instance.clone() {
                            let rname = self
                                .instance_name_by_id(&run_iid)
                                .unwrap_or_else(|| run_iid.clone());
                            let elapsed = self
                                .live_started_at
                                .map(|t| self.live_tick_epoch.max(now_epoch_secs()).saturating_sub(t))
                                .unwrap_or(0);
                            let iid_j = run_iid;
                            div()
                                .id("global-live-banner")
                                .cursor_pointer()
                                .h_flex()
                                .items_center()
                                .gap(px(7.))
                                .text_size(px(11.5))
                                .text_color(c(p.lav))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if this.selected_instance_id.as_deref() != Some(iid_j.as_str())
                                        || this.page != RuntimePage::Room
                                    {
                                        this.open_instance_room(iid_j.clone(), window, cx);
                                    }
                                }))
                                .child(crate::widgets::status_dot(p.lav))
                                .child(format!("{rname} 执行中 · {elapsed}s"))
                        } else {
                            div()
                                .id("frame-idle-stat")
                                .h_flex()
                                .items_center()
                                .gap(px(7.))
                                .text_size(px(11.5))
                                .text_color(c(p.ink_muted))
                                .child(crate::widgets::status_dot(if active_cnt > 0 { p.ok } else { p.ink_muted }))
                                .child(format!("{active_cnt} 条产线值班中"))
                        },
                    )
                    .child(
                        div()
                            .id("frame-ai-toggle")
                            .cursor_pointer()
                            .w(px(28.))
                            .h(px(28.))
                            .rounded(px(6.))
                            .bg(c(if ai_open { p.surface_soft } else { p.rail }))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, window, cx| {
                                if this.page == RuntimePage::Room {
                                    this.prefs.runtime_steward_open = !this.prefs.runtime_steward_open;
                                    this.save_prefs();
                                    if this.prefs.runtime_steward_open {
                                        this.refresh_current_room(window, cx);
                                    }
                                } else {
                                    this.prefs.runtime_fleet_open = !this.prefs.runtime_fleet_open;
                                    this.save_prefs();
                                    if this.prefs.runtime_fleet_open {
                                        this.refresh_fleet_state(cx);
                                    }
                                }
                                cx.notify();
                            }))
                            .child(crate::widgets::lucide_icon(
                                "sparkles",
                                14.5,
                                if ai_open { p.lav } else { p.ink_muted },
                            )),
                    ),
            );

        let mut inset_row = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .pr(px(8.))
            .pb(px(8.))
            .flex()
            .flex_row()
            .items_stretch()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(c(p.border))
                    .bg(c(p.page))
                    .overflow_hidden()
                    .v_flex()
                    .child(body),
            );

        if self.page == RuntimePage::Dashboard && self.prefs.runtime_fleet_open {
            inset_row = inset_row.child(
                div()
                    .ml(px(8.))
                    .h_full()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(c(p.border))
                    .bg(c(p.rail))
                    .overflow_hidden()
                    .child(self.render_fleet_drawer(cx)),
            );
        } else if self.page == RuntimePage::Room && self.prefs.runtime_steward_open {
            let det = self.current_detail.clone().unwrap_or(Value::Null);
            inset_row = inset_row.child(
                div()
                    .ml(px(8.))
                    .h_full()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(c(p.border))
                    .bg(c(p.rail))
                    .overflow_hidden()
                    .child(self.render_room_steward_drawer(&det, cx)),
            );
        }

        let mut root = div()
            .id("runtime-app-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .size_full()
            .relative()
            .font_family(crate::theme::SANS_FONT)
            .bg(c(p.rail))
            .text_color(c(p.ink))
            .text_sm()
            .flex()
            .flex_row()
            .items_stretch()
            .child(self.render_runtime_sidebar(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .v_flex()
                    .child(frame_strip)
                    .child(inset_row),
            );

        // 单一显式错误提示条（绝不重复渲染，点击关闭）
        if let Some(ref err) = self.action_error {
            let msg: SharedString = err.clone().into();
            root = root.child(
                div()
                    .id("runtime-error-banner")
                    .cursor_pointer()
                    .absolute()
                    .bottom(px(16.))
                    .left(px(20.))
                    .max_w(px(580.))
                    .px(px(14.))
                    .py(px(9.))
                    .rounded(px(8.))
                    .bg(c(p.err_soft))
                    .border_1()
                    .border_color(c(p.err_border))
                    .text_color(c(p.err))
                    .text_xs()
                    .font_bold()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.action_error = None;
                        cx.notify();
                    }))
                    .child(format!("⚠ {msg}  （点击关闭）")),
            );
        }

        // 轻量状态提示条（4 秒自动消失 + 适配夜间模式高对比色）
        if let Some(ref toast) = self.status_toast {
            let msg: SharedString = toast.clone().into();
            root = root.child(
                div()
                    .id("runtime-toast-banner")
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
                        this.status_toast = None;
                        cx.notify();
                    }))
                    .child(msg),
            );
        }

        // 模态弹窗层
        if self.active_modal != RuntimeModal::None {
            root = root.child(self.render_active_modal(window, cx));
        }

        root
    }
}
