// The kit's test modules, kept out of mod.rs (its size cap); pulled in with include!, so they stay children of `ui`.

#[cfg(test)]
mod button_test;
#[cfg(test)]
mod keyboard_ring_test;
#[cfg(test)]
mod keyboard_ring_occluded_test;
#[cfg(test)]
mod switch_held_key_test;
#[cfg(test)]
mod tooltip_wrap_test;
#[cfg(test)]
mod contrast_test;
#[cfg(test)]
mod light_contrast_test;
#[cfg(test)]
mod context_menu_test;
#[cfg(test)]
mod dialog_close_test;
#[cfg(test)]
mod dialog_fade_click_test;
#[cfg(test)]
mod dialog_focus_test;
#[cfg(test)]
mod window_root_keys_test;
#[cfg(test)]
mod window_border_test;

#[cfg(test)]
mod window_border_rules_test;

#[cfg(test)]
mod focus_reveal_test;

#[cfg(test)]
mod focus_trap_test;

#[cfg(test)]
mod window_root_rtl_test;

#[cfg(test)]
mod assets_own_test;
#[cfg(test)]
mod dialog_look_test;
#[cfg(test)]
mod dialog_selection_test;
#[cfg(test)]
mod dialog_stack_test;
#[cfg(test)]
mod dialog_test;
#[cfg(test)]
mod dialog_title_strip_test;
#[cfg(test)]
mod dropdown_keys_test;
#[cfg(test)]
mod modal_guard_test;
#[cfg(test)]
mod leftovers_parity_test;
#[cfg(test)]
mod icon_layout_test;
#[cfg(test)]
mod keystroke_spelling_test;
#[cfg(test)]
mod kit_boundaries_test;
#[cfg(test)]
mod edge_fade_rule_test;
#[cfg(test)]
mod menu_keys_test;
#[cfg(test)]
mod menu_nested_click_test;
#[cfg(test)]
mod menu_parity_test;
#[cfg(test)]
mod appear_click_test;
#[cfg(test)]
mod motion_own_test;
#[cfg(test)]
mod motion_parity_test;
#[cfg(test)]
mod motion_test;
#[cfg(test)]
mod popover_follow_test;
#[cfg(test)]
mod one_open_menu_test;
#[cfg(test)]
mod popover_test;
#[cfg(test)]
mod pressable_parity_test;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod text_area_a11y_test;
#[cfg(test)]
mod text_area_harness;
#[cfg(test)]
mod text_area_ime_test;
#[cfg(test)]
mod text_area_keys_test;
#[cfg(test)]
mod text_area_look_test;
#[cfg(test)]
mod text_area_parity_test;
#[cfg(test)]
mod text_area_passed_keys_test;
#[cfg(test)]
mod text_area_scroll_test;
#[cfg(test)]
mod text_area_tokens_harness;
#[cfg(test)]
mod text_area_tokens_ime_test;
#[cfg(test)]
mod text_area_tokens_look_test;
#[cfg(test)]
mod text_area_tokens_parity_test;
#[cfg(test)]
mod text_area_tokens_passed_keys_test;
#[cfg(test)]
mod text_area_tokens_test;
#[cfg(test)]
mod text_area_markdown_test;
#[cfg(test)]
mod md_live_test;
#[cfg(test)]
mod text_tokens_api_test;
#[cfg(test)]
mod text_edit_tests;
#[cfg(test)]
mod text_field_clear_focus_test;
#[cfg(test)]
mod text_input_a11y_cost_test;
#[cfg(test)]
mod text_input_a11y_test;
#[cfg(test)]
mod text_input_blink_test;
#[cfg(test)]
mod text_input_clipboard_test;
#[cfg(test)]
mod text_input_enter_test;
#[cfg(test)]
mod text_input_harness;
#[cfg(test)]
mod text_input_ime_events_test;
#[cfg(test)]
mod text_input_ime_rect_test;
#[cfg(test)]
mod text_input_ime_test;
#[cfg(test)]
mod text_input_keys_test;
#[cfg(test)]
mod text_input_korean_undo_test;
#[cfg(test)]
mod text_input_menu_in_list_test;

#[cfg(test)]
mod text_input_show_menu_test;
#[cfg(test)]
mod text_input_mouse_test;
#[cfg(test)]
mod text_input_parity_test;
#[cfg(test)]
mod text_input_passed_keys_test;
#[cfg(test)]
mod text_input_scroll_test;
#[cfg(test)]
mod text_input_select_end_scroll_test;
#[cfg(test)]
mod text_input_undo_test;
#[cfg(test)]
mod theme_font_test;
#[cfg(test)]
mod theme_load_test;
#[cfg(test)]
mod theme_match_test;
#[cfg(test)]
mod theme_switch_test;
#[cfg(test)]
mod themes_test;
#[cfg(test)]
mod toast_test;
#[cfg(test)]
mod toast_fade_out_test;
#[cfg(test)]
mod toast_stale_action_proof_test;
#[cfg(test)]
mod toggle_test;
#[cfg(test)]
mod segmented_icons_test;
#[cfg(test)]
mod command_list_look_test;
#[cfg(test)]
mod command_list_parity_test;
#[cfg(test)]
mod command_list_pick_test;
#[cfg(test)]
mod command_list_regress_test;
#[cfg(test)]
mod command_list_test;
#[cfg(test)]
mod small_pieces_parity_test;
#[cfg(test)]
mod toggle_disabled_regress_test;
#[cfg(test)]
mod toggle_focus_regress_test;
#[cfg(test)]
mod toggle_keys_test;
#[cfg(test)]
mod text_area_line_delete_test;
#[cfg(test)]
mod text_area_click_wrap_test;
#[cfg(test)]
mod text_area_a11y_trailing_break_test;
#[cfg(test)]
mod text_area_flex_test;
#[cfg(test)]
mod text_input_paste_hook_test;
#[cfg(test)]
mod text_input_read_only_test;
#[cfg(test)]
mod text_input_rebind_test;
#[cfg(test)]
mod text_input_merge_tokens_test;
#[cfg(test)]
mod text_input_paste_hook_reentry_test;
#[cfg(test)]
mod text_tokens_review_test;
#[cfg(test)]
mod text_edit_chip_accent_test;
#[cfg(test)]
mod code_editor_harness;
#[cfg(test)]
mod code_editor_look_test;
#[cfg(all(test, target_os = "macos"))]
mod code_editor_real_text_test;
#[cfg(test)]
mod code_editor_ime_test;
#[cfg(test)]
mod code_editor_keys_test;
#[cfg(test)]
mod code_editor_passed_keys_test;
#[cfg(test)]
mod code_editor_find_test;
#[cfg(test)]
mod code_editor_jump_test;
#[cfg(test)]
mod code_editor_large_test;
#[cfg(test)]
mod code_editor_reload_test;
#[cfg(test)]
mod code_editor_a11y_test;
#[cfg(test)]
mod code_editor_caps_test;
#[cfg(test)]
mod text_edit_version_test;
#[cfg(test)]
mod code_editor_review_test;
#[cfg(test)]
mod tab_list_test;
#[cfg(test)]
mod test_snapshot_parity_test;
#[cfg(test)]
mod code_editor_steps;
#[cfg(test)]
mod code_editor_pairs_test;
#[cfg(test)]
mod code_editor_indent_rules_test;
#[cfg(test)]
mod code_editor_pairs_passed_keys_test;
#[cfg(test)]
mod code_editor_fold_test;
#[cfg(test)]
mod code_editor_fold_edit_test;
#[cfg(test)]
mod code_editor_fold_a11y_test;
#[cfg(test)]
mod code_editor_fold_stale_test;
#[cfg(test)]
mod code_editor_fold_ime_stale_test;
#[cfg(test)]
mod scrollbar_theme_test;
#[cfg(test)]
mod scrollbar_parity_test;
#[cfg(test)]
mod scroll_bounce_parity_test;
#[cfg(test)]
mod scrollbar_renders_test;
#[cfg(test)]
mod scrollbar_reference;
#[cfg(test)]
mod scrollbar_motion_test;
#[cfg(test)]
mod selection_rig;
#[cfg(test)]
mod selection_parity_test;
#[cfg(test)]
mod selection_suppress_test;
#[cfg(test)]
mod selection_keep_test;
#[cfg(test)]
mod selection_dialog_test;
#[cfg(test)]
mod selection_scope_test;
#[cfg(all(test, target_os = "macos"))]
mod selection_ctrl_c_review_test;
#[cfg(test)]
mod selection_focus_bindings_review_test;
#[cfg(test)]
mod selection_root_focus_review_test;
#[cfg(test)]
mod code_editor_cursors;
#[cfg(test)]
mod code_editor_cursor_steps;
#[cfg(test)]
mod code_editor_cursors_add_test;
#[cfg(test)]
mod code_editor_cursors_paint_test;
#[cfg(test)]
mod code_editor_cursors_move_test;
#[cfg(test)]
mod code_editor_cursors_keys_test;
#[cfg(test)]
mod code_editor_cursors_copy_test;
#[cfg(test)]
mod code_editor_cursors_ime_test;
#[cfg(test)]
mod code_editor_cursors_a11y_test;
#[cfg(test)]
mod text_input_cursors_off_test;
#[cfg(test)]
mod code_editor_cursors_mouse_test;
#[cfg(test)]
mod code_editor_cursors_pointer_test;
#[cfg(test)]
mod code_editor_cursors_crlf_test;
#[cfg(test)]
mod code_editor_cursors_wrap_down_test;
#[cfg(test)]
mod code_editor_cursors_offview_home_test;
#[cfg(test)]
mod code_editor_cursors_type_test;
#[cfg(test)]
mod code_editor_cursors_delete_test;
#[cfg(test)]
mod code_editor_cursors_enter_test;
#[cfg(test)]
mod code_editor_cursors_indent_test;
#[cfg(test)]
mod code_editor_cursors_clip_test;
#[cfg(test)]
mod code_editor_cursors_undo_test;
#[cfg(test)]
mod code_editor_cursors_fold_test;
#[cfg(test)]
mod code_editor_cursors_edit_keys_test;
#[cfg(test)]
mod code_editor_cursors_noop_undo_test;
#[cfg(test)]
mod selection_departed_test;
#[cfg(test)]
mod code_editor_settled_test;
#[cfg(test)]
mod code_editor_bounce_test;
#[cfg(all(test, target_os = "macos"))]
mod code_editor_cjk_speed_test;
#[cfg(test)]
mod toast_lifetime_test;
#[cfg(test)]
mod account_chip_fit_test;
#[cfg(test)]
mod disabled_look_test;
#[cfg(test)]
mod disabled_look_controls_test;
#[cfg(test)]
mod command_list_role_test;
#[cfg(test)]
mod command_list_name_test;

#[cfg(test)]
mod focus_reveal_list_header_test;
