mod editor;
mod i18n;
mod native;
mod window;
use self::editor::{Editor, ModalAction};
use crate::{
    binding_validation::BindingValidationError,
    bindings::{self, BindingSnapshot, KeyToken},
    game_menu,
};
use anyhow::{Result, anyhow};
use std::{path::PathBuf, sync::OnceLock};
static CFG_PATH: OnceLock<PathBuf> = OnceLock::new();
struct UiState {
    editor: Option<Editor>,
    cfg_path: PathBuf,
}
pub fn start(cfg_path: PathBuf) -> Result<()> {
    if !crate::skill_page::active() {
        return Ok(());
    }
    i18n::set_lang(i18n::load_lang_from_cfg(&cfg_path));
    CFG_PATH.set(cfg_path).map_err(|_| anyhow!("UI already initialized"))?;
    native::install()
}

fn open_editor(cfg_path: &std::path::Path) -> Result<Option<Editor>> {
    let snapshot = BindingSnapshot::load(cfg_path)?;
    let Some(selection) = game_menu::current_selection() else {
        return Ok(None);
    };
    if bindings::category_for_uid(selection.uid).is_none() {
        return Ok(None);
    }
    let uid = selection.uid;
    if matches!(
        uid,
        crate::config::ASHINA_SIDESTEP | crate::config::ASHINA_RIGHT_SIDESTEP
    ) && !crate::inventory::sidestep_available(uid)
    {
        return Ok(None);
    }
    let Some(mut editor) = Editor::new(uid, snapshot) else {
        return Ok(None);
    };
    editor.menu_uid = selection.uid;
    editor.menu_category = selection.category;
    Ok(Some(editor))
}

#[derive(Debug)]
enum ClickAction {
    None,
    Close,
    Save,
    SaveSchemes(Vec<Vec<KeyToken>>, bool),
    ResetNow,
    ApplyProfile(String),
    DeleteProfile(String),
    RenameProfile(String),
    CreateProfile,
}

fn modal_action(editor: &mut Editor, index: usize) -> ClickAction {
    match editor.take_modal_action(index) {
        Some(ModalAction::Dismiss) | None => ClickAction::None,
        Some(ModalAction::ApplyMode(mode)) => {
            editor.apply_mode(mode);
            ClickAction::None
        }
        Some(ModalAction::OverwriteAndSave(schemes)) => ClickAction::SaveSchemes(schemes, true),
        Some(ModalAction::DeleteSelectedScheme) => {
            editor.delete_selected_scheme();
            ClickAction::None
        }
        Some(ModalAction::ApplyProfile(name)) => ClickAction::ApplyProfile(name),
        Some(ModalAction::DeleteProfile(name)) => ClickAction::DeleteProfile(name),
    }
}

fn apply_action(state: &mut UiState, action: ClickAction) {
    match action {
        ClickAction::None => {}
        ClickAction::Close => state.editor = None,
        ClickAction::Save => save_editor(state),
        ClickAction::SaveSchemes(schemes, overwrite) => save_editor_schemes(state, schemes, overwrite),
        ClickAction::ResetNow => reset_editor_binding(state),
        ClickAction::ApplyProfile(name) => apply_profile_action(state, &name),
        ClickAction::DeleteProfile(name) => delete_profile_action(state, &name),
        ClickAction::RenameProfile(name) => rename_profile_action(state, &name),
        ClickAction::CreateProfile => create_profile_action(state),
    }
}

fn save_editor(state: &mut UiState) {
    if let Some(editor) = state.editor.as_ref() {
        log::warn!(
            "ui: save request uid={} schemes={} dirty={}",
            editor.uid,
            editor.schemes.len(),
            editor.is_dirty()
        );
    }
    let schemes = {
        let Some(editor) = state.editor.as_mut() else {
            return;
        };
        if !editor.complete() {
            editor.show_message(i18n::pick("请先填完整每组键位", "Complete every scheme before saving."));
            return;
        }

        if let Err(message) = editor.tool_lock_save_value() {
            editor.show_message(&message);
            return;
        }
        if let Err(message) = editor.window_save_ms() {
            editor.show_message(&message);
            return;
        }

        let schemes = editor.all_keys();
        match editor.snapshot.validate_scheme_set(editor.uid, &schemes) {
            Ok(()) => schemes,
            Err(BindingValidationError::Occupied) => {
                let conflicts = editor.snapshot.conflicting_entries(editor.uid, &schemes);
                let mut names = Vec::new();
                for entry in conflicts {
                    let name = editor
                        .snapshot
                        .name(entry.uid)
                        .map(ToOwned::to_owned)
                        .unwrap_or_else(|| format!("UID {}", entry.uid));
                    if !names.contains(&name) {
                        names.push(name);
                    }
                }
                let conflict_names = if names.is_empty() {
                    i18n::pick("其他技能/忍具", "another combat art / prosthetic").to_string()
                } else {
                    names.join("、")
                };
                editor.show_overwrite_confirm(&conflict_names, schemes);
                return;
            }
            Err(error) => {
                editor.show_message(&i18n::validation_error(error));
                return;
            }
        }
    };

    save_editor_schemes(state, schemes, false);
}

fn save_editor_schemes(state: &mut UiState, schemes: Vec<Vec<KeyToken>>, overwrite: bool) {
    let tool_lock_ms = {
        let Some(editor) = state.editor.as_ref() else {
            return;
        };
        match editor.tool_lock_save_value() {
            Ok(value) => value,
            Err(message) => {
                if let Some(editor) = state.editor.as_mut() {
                    editor.show_message(&message);
                }
                return;
            }
        }
    };
    let windows = {
        let Some(editor) = state.editor.as_ref() else {
            return;
        };
        match editor.window_save_value() {
            Ok(value) => value,
            Err(message) => {
                if let Some(editor) = state.editor.as_mut() {
                    editor.show_message(&message);
                }
                return;
            }
        }
    };
    let result = {
        let Some(editor) = state.editor.as_ref() else {
            return;
        };
        if overwrite {
            bindings::save_ui_schemes_overwrite(&state.cfg_path, &editor.snapshot, editor.uid, schemes, tool_lock_ms)
        } else {
            bindings::save_ui_schemes(&state.cfg_path, &editor.snapshot, editor.uid, schemes, tool_lock_ms)
        }
    };

    match result {
        Ok(()) => {
            if let Some(windows) = windows {
                if let Err(error) = bindings::save_combo_windows(&state.cfg_path, windows) {
                    if let Some(editor) = state.editor.as_mut() {
                        editor.show_message(&format!("{}: {error:#}", i18n::pick("保存失败", "Save failed"),));
                    }
                    return;
                }
            }
            let (uid, name, mode, scheme_count) = state
                .editor
                .as_ref()
                .map(|editor| (editor.uid, editor.name.clone(), editor.mode(), editor.schemes.len()))
                .unwrap_or((0, String::new(), editor::BindingMode::Two, 0));
            bindings::request_reload();
            log::warn!("ui: saved uid={uid} name={name} mode={mode:?} schemes={scheme_count} overwrite={overwrite}");
            state.editor = None;
        }
        Err(error) => {
            if let Some(editor) = state.editor.as_mut() {
                editor.show_message(&format!("{}: {error:#}", i18n::pick("保存失败", "Save failed"),));
            }
        }
    }
}

fn apply_profile_action(state: &mut UiState, file: &str) {
    match bindings::apply_profile(&state.cfg_path, file) {
        Ok(()) => {
            bindings::request_reload();
            reload_editor(state);
            log::warn!("ui: applied profile file={file}");
        }
        Err(error) => {
            if let Some(editor) = state.editor.as_mut() {
                editor.show_message(&format!(
                    "{}: {error:#}",
                    i18n::pick("应用方案失败", "Apply profile failed")
                ));
            }
        }
    }
}

/// Rebuild the open editor from the (re)loaded active keybinds.
fn reload_editor(state: &mut UiState) {
    let Some((uid, menu_uid, menu_category)) = state
        .editor
        .as_ref()
        .map(|editor| (editor.uid, editor.menu_uid, editor.menu_category))
    else {
        return;
    };
    match BindingSnapshot::load(&state.cfg_path) {
        Ok(snapshot) => {
            if let Some(mut editor) = Editor::new(uid, snapshot) {
                editor.menu_uid = menu_uid;
                editor.menu_category = menu_category;
                state.editor = Some(editor);
            }
        }
        Err(error) => log::warn!("ui: cannot reload keybinds: {error:#}"),
    }
}

/// Create a new profile file from what the editor currently shows. The new
/// file is selected but not switched to; `应用方案` does the switch.
fn create_profile_action(state: &mut UiState) {
    let Some(editor) = state.editor.as_mut() else {
        return;
    };
    let raw_name = editor.next_profile_name();
    let suffix = match bindings::sanitize_profile_name(&raw_name) {
        Ok(suffix) => suffix,
        Err(error) => {
            editor.show_message(&error.to_string());
            return;
        }
    };
    let result = bindings::create_profile(&state.cfg_path, &suffix);
    match result {
        Ok(file) => {
            let profiles = bindings::list_profiles(&state.cfg_path);
            let active = bindings::active_bind_file_name(&state.cfg_path);
            if let Some(editor) = state.editor.as_mut() {
                editor.set_profiles(profiles, active);
                if let Some(index) = editor.profiles.iter().position(|name| name == &file) {
                    editor.profile_selected = index;
                }
                editor.clear_profile_name();
                editor.deactivate_profile_name();
            }
            log::warn!("ui: created profile file={file}");
        }
        Err(error) => {
            if let Some(editor) = state.editor.as_mut() {
                editor.show_message(&format!(
                    "{}: {error:#}",
                    i18n::pick("新建方案失败", "Create profile failed")
                ));
            }
        }
    }
}

fn rename_profile_action(state: &mut UiState, file: &str) {
    let Some(editor) = state.editor.as_mut() else {
        return;
    };
    let raw_name = editor.profile_name_text().trim().to_string();
    if raw_name.is_empty() {
        editor.show_message(i18n::pick(
            "请先在「方案名」里输入新名称",
            "Type a new name in the profile name field first.",
        ));
        return;
    }
    let suffix = match bindings::sanitize_profile_name(&raw_name) {
        Ok(suffix) => suffix,
        Err(error) => {
            editor.show_message(&error.to_string());
            return;
        }
    };
    match bindings::rename_profile(&state.cfg_path, file, &suffix) {
        Ok(new_file) => {
            reload_editor(state);
            if let Some(editor) = state.editor.as_mut() {
                editor.clear_profile_name();
                editor.deactivate_profile_name();
                if let Some(index) = editor.profiles.iter().position(|name| name == &new_file) {
                    editor.profile_selected = index;
                }
            }
            log::warn!("ui: renamed profile {file} -> {new_file}");
        }
        Err(error) => {
            if let Some(editor) = state.editor.as_mut() {
                editor.show_message(&format!("{}: {error:#}", i18n::pick("重命名失败", "Rename failed")));
            }
        }
    }
}

fn delete_profile_action(state: &mut UiState, file: &str) {
    match bindings::delete_profile(&state.cfg_path, file) {
        Ok(()) => {
            reload_editor(state);
            log::warn!("ui: deleted profile file={file}");
        }
        Err(error) => {
            if let Some(editor) = state.editor.as_mut() {
                editor.show_message(&format!(
                    "{}: {error:#}",
                    i18n::pick("删除方案失败", "Delete profile failed")
                ));
            }
        }
    }
}

fn reset_editor_binding(state: &mut UiState) {
    let (uid, name) = match state.editor.as_ref() {
        Some(editor) => (editor.uid, editor.name.clone()),
        None => return,
    };
    match bindings::reset_ui_binding(&state.cfg_path, uid) {
        Ok(()) => {
            bindings::request_reload();
            log::warn!("ui: reset uid={uid} name={name}");
            state.editor = None;
        }
        Err(error) => {
            if let Some(editor) = state.editor.as_mut() {
                editor.show_message(&format!("{}: {error:#}", i18n::pick("重置失败", "Reset failed"),));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::editor::Editor;

    pub(super) fn conflict_state() -> (UiState, std::path::PathBuf) {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("bi-conflict-{unique}"));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = dir.join("battle_instinct.cfg");
        std::fs::write(&cfg, "").unwrap();
        std::fs::write(
            dir.join(bindings::KEYBIND_FILE),
            r#"{"version":3,"bindings":[{"uid":7100,"keys":["Interact","Attack"]}]}"#,
        )
        .unwrap();
        let snapshot = BindingSnapshot::load(&cfg).unwrap();
        let mut editor = Editor::new(5200, snapshot).unwrap();
        editor.click_key(KeyToken::Interact);
        editor.click_key(KeyToken::Attack);
        let state = UiState {
            editor: Some(editor),
            cfg_path: cfg.clone(),
        };
        (state, dir)
    }

    #[test]
    fn saving_occupied_keys_asks_before_overwriting() {
        let (mut state, dir) = conflict_state();
        save_editor(&mut state);
        let modal = state
            .editor
            .as_ref()
            .unwrap()
            .modal
            .as_ref()
            .expect("overwrite modal should be shown");
        assert!(matches!(modal.buttons[0].action, ModalAction::OverwriteAndSave(_)));
        assert!(matches!(modal.buttons[1].action, ModalAction::Dismiss));
        let _ = std::fs::remove_dir_all(dir);
    }
}
