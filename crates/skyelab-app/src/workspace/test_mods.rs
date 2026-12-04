// The workspace's test modules, kept out of mod.rs (its size cap); pulled in with include!, so they stay children of
// `workspace`.

#[cfg(all(test, unix))]
mod accounts_file_reread_test;
// Unix: the rows show `~/` paths and the rig's gh is a shell script.
#[cfg(all(test, unix))]
mod add_project_bind_test;
#[cfg(all(test, unix, debug_assertions))]
mod add_project_clone_test;
#[cfg(all(test, unix))]
mod add_project_account_pick_test;
#[cfg(all(test, unix))]
mod add_project_query_clear_test;
#[cfg(all(test, unix))]
mod add_project_keys_test;
#[cfg(all(test, unix))]
mod add_project_new_test;
#[cfg(all(test, unix))]
mod add_project_rig;
#[cfg(all(test, unix))]
mod add_project_test;
#[cfg(test)]
mod agent_bin_test;
#[cfg(all(test, unix))]
mod browser_agent_cap_test;
#[cfg(all(test, unix))]
mod browser_agent_review_test;
#[cfg(all(test, unix))]
mod browser_agent_test;
#[cfg(all(test, unix))]
mod browser_controls_test;
#[cfg(test)]
mod browser_chrome_test;
#[cfg(test)]
mod browser_tests;
#[cfg(test)]
mod changes_model_test;
#[cfg(test)]
mod changes_tests;
#[cfg(all(test, unix))]
mod checkpoint_midturn_test;
#[cfg(test)]
mod checkpoint_purge_test;
#[cfg(all(test, unix))]
mod checkpoint_turns_test;
#[cfg(all(test, unix))]
mod claude_folded_turns_test;
#[cfg(test)]
mod close_tab_test;
#[cfg(all(test, unix))] // the fake codex is a shell script
mod codex_hook_status_test;
#[cfg(all(test, unix))]
mod codex_open_failure_turns_test;
#[cfg(all(test, unix))] // the fake codex is a shell script
mod codex_thread_prefix_test;
#[cfg(all(test, unix))] // the fake codex is a shell script
mod codex_session_gone_test;
#[cfg(all(test, unix))] // the fake codex is a shell script
mod codex_thread_test;
#[cfg(all(test, unix))]
mod commit_hook_env_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod git_menu_signin_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod changes_signin_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod changes_signin_stale_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod side_chat_switch_race_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod side_chat_meter_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod gh_login_text_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod branch_picker_turn_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod branch_picker_anchor_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod branch_picker_enter_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod footer_one_row_test;
#[cfg(all(test, unix))]
mod composer_footer_fit_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod changes_default_ticks_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod changes_ticks_follow_thread_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod changes_no_ticks_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod changes_ticks_edge_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod composer_new_thread_pickers_test;
#[cfg(test)]
mod commit_label_untracked_test;
#[cfg(all(test, unix))]
mod changes_merge_untracked_test;
#[cfg(test)]
mod changes_ticks_unknown_tree_test;
#[cfg(all(test, unix))]
mod changes_generate_untracked_test;
#[cfg(test)]
mod commit_snapshot_test;
#[cfg(all(test, unix))]
mod compare_base_test;
#[cfg(all(test, unix))]
mod compare_cap_test;
#[cfg(test)]
mod compare_pin_test;
#[cfg(all(test, unix))]
mod compare_test;
#[cfg(test)]
mod delegation_test;
#[cfg(test)]
mod delegation_tests;
#[cfg(all(test, unix))]
mod outside_harness;
#[cfg(all(test, unix))]
mod outside_mcp_test;
#[cfg(all(test, unix))]
mod outside_mcp_revoke_test;
#[cfg(all(test, unix))]
mod outside_mcp_reach_test;
#[cfg(all(test, unix))]
mod outside_mcp_refuse_test;
#[cfg(all(test, unix))]
mod outside_mcp_secret_test;
#[cfg(all(test, unix))]
mod outside_child_tools_test;
#[cfg(all(test, unix))]
mod outside_cli_test;
#[cfg(all(test, unix))]
mod delegation_window_close_test;
#[cfg(test)]
mod device_agent_test;
#[cfg(test)]
mod devices_names_test;
#[cfg(test)]
mod devices_review_tests;
#[cfg(test)]
mod device_screenshot_bomb_test;
#[cfg(test)]
mod devices_tests;
#[cfg(test)]
mod diff_prefs_test;
#[cfg(test)]
mod drive_rebound_test;
#[cfg(test)]
mod env_approval_test;
#[cfg(test)]
mod env_flat_list_test;
#[cfg(test)]
mod env_followups_test;
#[cfg(test)]
mod env_forward_test;
#[cfg(test)]
mod env_harness;
#[cfg(test)]
mod env_cache_test;
#[cfg(test)]
mod env_identity_gate_test;
#[cfg(test)]
mod env_picker_test;
#[cfg(test)]
mod env_pin_test;
#[cfg(test)]
mod env_shelve_test;
#[cfg(test)]
mod env_prompt_loss_test;
#[cfg(test)]
mod env_queue_test;
#[cfg(test)]
mod env_states_test;
#[cfg(test)]
mod local_shell_test;
#[cfg(test)]
mod dock_motion_test;
#[cfg(test)]
mod sidebar_drag_test;
#[cfg(test)]
mod env_one_app_test;
#[cfg(test)]
mod remote_view_test;
#[cfg(test)]
mod env_whois_test;
#[cfg(all(test, unix))]
mod exit_holding_stdout_test;
#[cfg(test)]
mod focus_areas_test;
#[cfg(test)]
mod folder_watch_test;
#[cfg(all(test, unix))] // uses publish_test's fake-gh helpers
mod generate_text_test;
#[cfg(test)]
mod image_bombs_test;
#[cfg(test)]
mod image_viewer_test;
#[cfg(all(test, unix))]
mod import_refused_test;
#[cfg(all(test, unix))]
mod import_sessions_test;
// Unix like the other import tests: their rig's helpers are unix-only.
#[cfg(all(test, unix))]
mod import_t3_rig;
#[cfg(all(test, unix))]
mod import_t3_write_test;
// Unix: the fake agent is a shell script.
#[cfg(all(test, unix))]
mod import_t3_resume_test;
#[cfg(all(test, unix))]
mod import_t3_readonly_test;
#[cfg(all(test, unix))]
mod import_t3_dialog_test;
#[cfg(all(test, unix))]
mod import_t3_review_test;
#[cfg(all(test, unix))]
mod import_t3_ticks_test;
#[cfg(test)]
mod layout_test;
#[cfg(test)]
mod dock_fit_test;
#[cfg(all(test, unix))]
mod panel_narrow_test;
#[cfg(all(test, unix))]
mod panel_overlay_a11y_test;
#[cfg(all(test, unix))]
mod panel_drag_save_test;
#[cfg(all(test, unix))]
mod panel_zoom_float_test;
#[cfg(all(test, unix))]
mod panel_sidebar_toggle_test;
#[cfg(all(test, unix))]
mod panel_focus_trap_test;
#[cfg(test)]
mod left_rail_test;
#[cfg(all(test, unix))] // the fake claude is a shell script
mod login_banner_test;
#[cfg(test)]
mod long_thread_test;
#[cfg(test)]
pub(crate) mod manage_harness;
#[cfg(test)]
mod manage_projects_test;
#[cfg(test)]
mod manage_threads_test;
#[cfg(all(test, unix))] // the fake claude is a shell script
mod quit_guard_test;
#[cfg(all(test, unix))] // the fake claude is a shell script
mod quit_no_window_test;
#[cfg(test)]
mod mermaid_cap_test;
#[cfg(test)]
mod mermaid_href_test;
#[cfg(test)]
mod mermaid_test;
#[cfg(test)]
mod multi_window_test;
#[cfg(all(test, unix))] // the fake claude is a shell script
mod chat_lane_windows_test;
#[cfg(all(test, unix))]
mod onboarding_test;
#[cfg(test)]
mod palette_remote_test;
#[cfg(test)]
mod palette_search_test;
#[cfg(test)]
mod palette_gallery_test;
#[cfg(test)]
mod palette_test;
#[cfg(test)]
mod palette_redraw_test;
#[cfg(test)]
mod palette_pages_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod permission_mode_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod permission_thread_test;

#[cfg(all(test, unix))] // the fake agent is a shell script
mod project_rules_flow_test;
#[cfg(test)]
mod project_rules_page_test;
#[cfg(all(test, unix))]
mod pr_reopen_test;
#[cfg(all(test, unix))]
mod project_unread_restart_test;
#[cfg(test)]
mod prompt_handoff_test;
#[cfg(all(test, unix))] // the fake gh is a shell script
mod publish_test;
#[cfg(all(test, unix))]
mod analytics_git_test;
#[cfg(all(test, unix))]
mod remote_owned_test;
#[cfg(all(test, unix))]
mod remote_owned_gate_test;
#[cfg(all(test, unix))]
mod remote_owned_queue_test;
#[cfg(test)]
mod remote_resume_reply_test;
#[cfg(test)]
mod remote_resume_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod remote_start_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod relaunch_state_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod review_cta_folder_test;
#[cfg(test)]
mod review_fixes_tests;
#[cfg(test)]
mod review_stale_config_test;
#[cfg(test)]
mod save_retry_stop_test;
#[cfg(test)]
mod save_retry_test;
#[cfg(test)]
mod save_turns_test;
#[cfg(all(test, unix))]
mod saved_view_draft_test;
#[cfg(test)]
mod scratch_test;
#[cfg(all(test, unix))]
mod scripts_env_test;
#[cfg(test)]
mod scripts_palette_test;
#[cfg(test)]
mod settings_modal_test;
#[cfg(test)]
mod behind_modal_a11y_test;
#[cfg(test)]
mod settings_rail_a11y_test;
#[cfg(test)]
mod sidebar_tests;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod single_view_merge_test;
#[cfg(all(test, unix))]
mod single_view_test;
#[cfg(test)]
mod stale_idle_test;
#[cfg(test)]
mod stale_status_test;
#[cfg(all(test, unix))]
mod terminal_close_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod terminal_context_test;
#[cfg(all(test, unix))] // runs /bin/sh
mod terminal_menu_test;
#[cfg(test)]
mod terminal_env_test;
#[cfg(test)]
mod terminal_link_subdir_test;
#[cfg(test)]
mod terminal_link_test;
#[cfg(test)]
mod terminal_owner_test;
#[cfg(all(test, unix))]
mod login_terminal_test;
#[cfg(all(test, unix))]
mod terminal_restore_order_test;
#[cfg(all(test, unix))]
mod terminal_restore_test;
#[cfg(test)]
mod terminal_split_test;
#[cfg(all(test, unix))]
mod click_focus_test;
#[cfg(all(test, unix))]
mod terminal_title_test;
#[cfg(test)]
mod tests;
#[cfg(all(test, unix))]
mod thread_close_starting_test;
#[cfg(test)]
mod thread_keys_test;
#[cfg(test)]
mod thread_model_test;
#[cfg(test)]
mod threads_test;
#[cfg(test)]
mod timeline_tests;
#[cfg(test)]
mod turn_result_wait_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod unread_test;
#[cfg(test)]
mod window_restore_test;
#[cfg(test)]
mod timeline_follow_test;
#[cfg(test)]
mod remote_fold_offset_test;
#[cfg(test)]
mod tool_summary_test;
#[cfg(test)]
mod timeline_scroll_jump_test;

#[cfg(all(test, unix))] // the fake agent is a shell script
mod timeline_smooth_follow_test;
#[cfg(all(test, unix))]
mod scroll_to_end_backing_test;
#[cfg(all(test, unix))]
mod turn_line_first_item_cut_test;

#[cfg(all(test, unix))] // the fake agent is a shell script
mod timeline_focus_reveal_test;

#[cfg(all(test, unix))] // the fake agent is a shell script
mod timeline_focus_follow_test;

#[cfg(all(test, unix))]
mod timeline_keep_reader_test;
#[cfg(all(test, unix))]
mod timeline_send_follow_proof_test;
#[cfg(test)]
mod window_scroll_test;
#[cfg(all(test, unix))]
mod worktree_base_test;
#[cfg(test)]
mod worktree_discard_test;
#[cfg(test)]
mod worktree_followups_test;
#[cfg(test)]
mod worktree_guard_test;
#[cfg(test)]
mod worktree_review_test;
#[cfg(test)]
mod worktree_thread_test;
#[cfg(all(test, unix))]
mod new_thread_no_finder_test;
#[cfg(all(test, unix))]
mod new_thread_project_test;
// Unix: the fake agent is a shell script.
#[cfg(all(test, unix))]
mod thread_branch_label_test;
#[cfg(all(test, unix))]
mod onboarding_agents_test;
#[cfg(all(test, unix))]
mod onboarding_idle_test;
#[cfg(all(test, unix))]
mod onboarding_import_test;
#[cfg(all(test, unix))]
mod onboarding_steps_test;
#[cfg(all(test, unix))]
mod onboarding_theme_test;
#[cfg(all(test, unix))]
mod onboarding_import_back_test;
#[cfg(all(test, unix))]
mod onboarding_ticks_test;
#[cfg(all(test, unix))]
mod add_project_overlap_test;
#[cfg(all(test, unix))]
mod mcp_sign_in_test;

#[cfg(all(test, unix))] // the fake antigravity is a shell script
mod antigravity_thread_test;
#[cfg(all(test, unix))]
mod antigravity_plan_test;
#[cfg(all(test, unix))] // the fake cursor is a shell script
mod cursor_thread_test;
#[cfg(test)]
mod devices_toggle_test;
#[cfg(all(test, unix))]
mod dock_menu_test;
#[cfg(all(test, unix))]
mod dock_terminal_menu_test;
#[cfg(all(test, unix))]
mod terminal_controls_test;
#[cfg(all(test, unix))]
mod onboarding_docks_test;
#[cfg(all(test, unix))]
mod drawer_review_test;
#[cfg(all(test, unix))]
mod round9_names_test;
#[cfg(all(test, unix))] // the fake claude is a shell script
mod background_hub_test;
#[cfg(all(test, unix))]
mod background_idle_quit_test;
#[cfg(all(test, unix))]
pub(crate) mod background_keep_test;
#[cfg(all(test, unix))]
mod background_last_window_test;
#[cfg(all(test, unix))]
mod resume_after_restart_test;
#[cfg(all(test, unix))]
mod tab_context_menu_test;
#[cfg(all(test, unix))]
mod timeline_menu_test;
#[cfg(all(test, unix))]
mod show_menu_nodes_test;
#[cfg(all(test, unix))]
mod remote_delegation_tests;

#[cfg(all(test, unix))]
mod palette_highlight_reset_test;

#[cfg(all(test, unix))]
mod palette_click_focus_test;
#[cfg(all(test, unix))]
mod dock_tab_name_test;
#[cfg(all(test, unix))]
mod approval_view_all_test;
#[cfg(all(test, unix))]
mod approval_full_diff_test;
#[cfg(all(test, unix))]
mod plan_waits_test;
#[cfg(all(test, unix))]
mod lineage_relaunch_done_test;
#[cfg(all(test, unix))]
mod approval_diff_resize_test;
#[cfg(all(test, unix))]
mod approval_cut_box_test;
#[cfg(test)]
mod sidebar_search_width_test;
#[cfg(test)]
mod sidebar_bottom_fade_test;
#[cfg(test)]
mod diff_viewer_test;
#[cfg(test)]
mod diff_viewer_page_up_test;
#[cfg(test)]
mod diff_viewer_drag_out_test;
#[cfg(test)]
mod diff_viewer_midpoint_test;
#[cfg(all(test, unix))] // uses publish_test's fixture (the fake gh is a shell script)
mod text_areas_moved_test;
#[cfg(all(test, unix))]
mod add_project_double_pick_test;
#[cfg(all(test, unix))]
mod markdown_skin_test;
#[cfg(test)]
mod markdown_model_test;
#[cfg(test)]
mod markdown_model_stream_test;
#[cfg(test)]
mod markdown_html_parity_test;
#[cfg(test)]
mod markdown_draw_test;
#[cfg(test)]
mod markdown_draw_stream_test;
#[cfg(all(test, unix))]
mod markdown_own_test;
#[cfg(test)]
mod markdown_draw_marks_test;
#[cfg(test)]
mod markdown_draw_flow_test;
#[cfg(all(test, unix))]
mod markdown_own_flow_test;
#[cfg(test)]
mod markdown_own_flow_hang_test;
#[cfg(test)]
mod markdown_draw_img_size_test;
#[cfg(test)]
mod markdown_draw_table_test;
#[cfg(test)]
mod markdown_table_narrow_test;
#[cfg(test)]
mod markdown_table_scroll_test;
#[cfg(test)]
mod markdown_table_edge_cue_test;
#[cfg(all(test, unix))]
mod markdown_own_table_test;
#[cfg(test)]
mod markdown_select_parity_test;
#[cfg(all(test, unix))]
mod markdown_select_app_test;
#[cfg(all(test, unix))]
mod markdown_select_cjk_test;
#[cfg(all(test, unix))]
mod markdown_select_reuse_review_test;
#[cfg(all(test, unix))]
mod markdown_select_scroll_restart_review_test;
#[cfg(test)]
mod diff_viewer_parity_test;
#[cfg(test)]
mod diff_viewer_one_engine_test;
#[cfg(test)]
mod diff_viewer_suppress_test;
#[cfg(test)]
mod diff_viewer_wheel_hold_test;
#[cfg(test)]
mod reply_links_bold_test;
#[cfg(test)]
mod ask_detail_lines_test;
#[cfg(test)]
mod approval_rows_test;
#[cfg(test)]
mod read_row_path_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod thread_control_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod stop_after_interrupt_test;
#[cfg(all(test, unix))]
mod status_follows_draft_test;
#[cfg(all(test, unix))]
mod terminal_follows_thread_test;
#[cfg(all(test, unix))]
mod terminal_drawer_scope_test;
#[cfg(all(test, unix))]
mod terminal_remote_scope_test;
#[cfg(all(test, unix))]
mod add_project_bound_recent_test;
#[cfg(test)]
mod sidebar_preview_test;
#[cfg(all(test, unix))]
mod connect_dialog_test;
#[cfg(all(test, unix))]
mod connect_flow_test;
#[cfg(all(test, unix))]
mod connect_status_test;
#[cfg(all(test, unix))]
mod connect_arm_test;
#[cfg(test)]
mod tool_search_reveal_test;
#[cfg(all(test, unix))]
mod connected_apps_redraw_test;
#[cfg(all(test, unix))]
mod connect_other_window_test;
#[cfg(test)]
mod lineage_child_title_test;
#[cfg(test)]
mod lineage_labels_test;
#[cfg(test)]
mod details_tick_test;
#[cfg(test)]
mod skyelab_tool_rows_test;
#[cfg(test)]
mod tool_search_row_test;
#[cfg(test)]
mod child_waiting_row_test;
#[cfg(test)]
mod skyelab_tool_link_test;
#[cfg(test)]
mod child_asks_parent_test;
#[cfg(test)]
mod subagent_banner_names_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod approval_status_node_test;
#[cfg(all(test, unix))]
mod side_chat_mode_label_test;
#[cfg(test)]
mod lineage_review_test;
#[cfg(all(test, unix))]
mod approval_command_once_test;
#[cfg(all(test, unix))]
mod approval_hidden_chars_test;
#[cfg(all(test, unix))]
mod codex_hidden_card_test;
#[cfg(all(test, unix))]
mod timeline_hidden_chars_test;
#[cfg(all(test, unix))]
mod pending_call_rows_test;
#[cfg(all(test, unix))]
mod undelivered_prompt_test;
#[cfg(all(test, unix))]
mod approval_command_cap_test;

#[cfg(all(test, unix))]
mod a11y_gaps_thread_test;
#[cfg(all(test, unix))]
mod terminal_close_name_test;
#[cfg(all(test, unix))]
mod approval_label_tail_test;
// #78, #83: names cut so they stay distinguishable; the narrow tools panel's Changes header and side chat footer.
#[cfg(test)]
mod changes_header_fit_test;
#[cfg(test)]
mod changes_names_fit_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod composer_branch_fit_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod side_chat_footer_wrap_test;
#[cfg(test)]
mod changes_folder_fit_test;
// #201, #211: a narrow Changes tab stacks its list above the diff; a cut diff line fades.
#[cfg(test)]
mod changes_stack_fit_test;
#[cfg(all(test, unix))] // the rig runs the fake agent, a shell script
mod sidebar_names_fit_test;
#[cfg(all(test, unix))] // the rig runs the fake agent, a shell script
mod sidebar_meta_test;
#[cfg(test)]
mod tab_title_a11y_test;
#[cfg(test)]
mod sidebar_search_rank_test;

#[cfg(all(test, unix))]
mod whole_reply_fade_test;

#[cfg(all(test, unix))]
mod floating_composer_test;

#[cfg(test)]
mod dock_restore_test;

#[cfg(test)]
mod update_notice_test;

#[cfg(all(test, unix))]
mod whole_reply_then_result_test;
#[cfg(all(test, unix))]
mod floating_minimap_test;
#[cfg(all(test, unix))]
mod floating_page_test;
#[cfg(all(test, unix))]
mod account_chip_settings_test;
#[cfg(all(test, unix))]
mod details_card_reset_test;
#[cfg(test)]
mod details_branch_checked_out_test;
#[cfg(test)]
mod details_title_ellipsis_test;
#[cfg(all(test, unix))]
mod branch_picker_create_only_test;
#[cfg(test)]
mod settings_scrim_rail_test;
#[cfg(test)]
mod toast_fade_measure_test;
#[cfg(test)]
mod child_title_prompt_test;
#[cfg(all(test, unix))]
mod details_branch_redraw_test;
#[cfg(all(test, unix))]
mod details_branch_agent_switch_test;
#[cfg(all(test, unix))]
mod branch_popover_card_test;
#[cfg(all(test, unix))]
mod side_chat_turn_files_test;
#[cfg(all(test, unix))]
mod timeline_turn_end_follow_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod side_chat_account_cut_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod panel_sheet_header_open_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod panel_sheet_modal_test;
#[cfg(all(test, unix))]
mod dock_sheet_close_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod stub_labels_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod side_chat_account_order_test;
#[cfg(all(test, unix))]
mod concurrent_turn_files_test;
#[cfg(all(test, unix))]
mod rewind_shared_folder_test;
#[cfg(all(test, unix))]
mod changes_follow_thread_turns_test;
#[cfg(all(test, unix))]
mod turn_attribution_gaps_test;
#[cfg(all(test, unix))] // the fake agent is a shell script
mod footer_account_branch_order_test;

#[cfg(all(test, unix))]
pub(super) mod focus_rig;
#[cfg(all(test, unix))]
mod surfaces_tab_test;
#[cfg(all(test, unix))]
mod timeline_shift_tab_turns_test;
#[cfg(all(test, unix))]
mod sidebar_keys_test;
#[cfg(all(test, unix))]
mod button_keys_test;
#[cfg(all(test, unix))]
mod sidebar_list_button_enter_test;
#[cfg(all(test, unix))]
mod sidebar_down_selected_test;
include!("test_mods_focus.rs");
include!("test_mods_footer.rs");
