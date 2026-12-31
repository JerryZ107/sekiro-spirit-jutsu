use super::i18n;
use crate::binding_validation::BindingValidationError;
use crate::bindings::{BindingCategory, BindingSnapshot, KeyToken};
use crate::config::{ASHINA_RIGHT_SIDESTEP, ASHINA_SIDESTEP, ComboWindows};

/// Number of global combo-window inputs shown in the editor.
pub const WINDOW_FIELD_COUNT: usize = 3;

/// One of the three global combo-window inputs, edited in seconds.
#[derive(Clone, Debug)]
pub struct WindowField {
    text: String,
    original: String,
    active: bool,
    replace_on_type: bool,
}

impl WindowField {
    fn new(ms: u32) -> WindowField {
        let text = format_window_ms(ms);
        WindowField {
            original: text.clone(),
            text,
            active: false,
            replace_on_type: false,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    fn is_dirty(&self) -> bool {
        self.text != self.original
    }

    fn mark_saved(&mut self) {
        self.original = self.text.clone();
    }

    fn activate(&mut self) {
        self.active = true;
        self.replace_on_type = true;
    }

    fn deactivate(&mut self) {
        self.active = false;
        self.replace_on_type = false;
    }

    fn push_char(&mut self, value: char) {
        if !value.is_ascii_digit() && value != '.' {
            return;
        }
        if self.replace_on_type {
            self.text.clear();
            self.replace_on_type = false;
        }
        if value == '.' && self.text.contains('.') {
            return;
        }
        if self.text.len() >= 6 {
            return;
        }
        self.text.push(value);
    }

    fn backspace(&mut self) {
        if self.replace_on_type {
            self.text.clear();
            self.replace_on_type = false;
        } else {
            self.text.pop();
        }
    }

    fn parse_ms(&self) -> Result<u32, String> {
        let value = self.text.trim().trim_end_matches('s').trim();
        let secs = value.parse::<f32>().map_err(|_| window_error())?;
        if !secs.is_finite() || !(0.01..=5.0).contains(&secs) {
            return Err(window_error());
        }
        Ok((secs * 1000.0).round() as u32)
    }
}

fn window_error() -> String {
    i18n::pick(
        "连招时限格式无效，请输入 0.01–5 之间的秒数",
        "Invalid combo window; enter seconds from 0.01 to 5.",
    )
    .to_string()
}

fn format_window_ms(ms: u32) -> String {
    let text = format!("{:.2}", ms as f32 / 1000.0);
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindingMode {
    Single,
    Two,
    Three,
}

impl BindingMode {
    pub fn label(self) -> &'static str {
        match self {
            BindingMode::Single => i18n::pick("单键触发", "Single-key"),
            BindingMode::Two => i18n::pick("双键触发", "Two-key"),
            BindingMode::Three => i18n::pick("三键触发", "Three-key"),
        }
    }

    fn slot_count(self) -> usize {
        match self {
            BindingMode::Single => 1,
            BindingMode::Two => 2,
            BindingMode::Three => 3,
        }
    }
}

const COMBAT_ART_MODES: &[BindingMode] = &[BindingMode::Two, BindingMode::Three];
const PROSTHETIC_MODES: &[BindingMode] = &[BindingMode::Single, BindingMode::Two, BindingMode::Three];

fn legal_modes(category: BindingCategory) -> &'static [BindingMode] {
    match category {
        BindingCategory::CombatArt => COMBAT_ART_MODES,
        BindingCategory::Prosthetic => PROSTHETIC_MODES,
    }
}

#[derive(Clone, Debug)]
pub enum ModalAction {
    Dismiss,
    ApplyMode(BindingMode),
    OverwriteAndSave(Vec<Vec<KeyToken>>),
    DeleteSelectedScheme,
    ApplyProfile(String),
    DeleteProfile(String),
}

#[derive(Clone, Debug)]
pub struct ModalButton {
    pub label: String,
    pub action: ModalAction,
}

#[derive(Clone, Debug)]
pub struct Modal {
    pub message: String,
    pub buttons: Vec<ModalButton>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemeDraft {
    pub slots: Vec<Option<KeyToken>>,
}

impl SchemeDraft {
    fn blank(mode: BindingMode) -> SchemeDraft {
        SchemeDraft {
            slots: vec![None; mode.slot_count()],
        }
    }

    fn from_keys(keys: &[KeyToken]) -> SchemeDraft {
        SchemeDraft {
            slots: keys.iter().copied().map(Some).collect(),
        }
    }

    pub fn mode(&self) -> BindingMode {
        match self.slots.len() {
            0 | 1 => BindingMode::Single,
            2 => BindingMode::Two,
            _ => BindingMode::Three,
        }
    }

    pub fn complete(&self) -> bool {
        !self.slots.is_empty() && self.slots.iter().all(Option::is_some)
    }

    pub fn keys(&self) -> Vec<KeyToken> {
        self.slots.iter().flatten().copied().collect()
    }
}

#[derive(Clone, Debug)]
pub struct Editor {
    pub uid: u32,
    pub name: String,
    pub category: BindingCategory,
    pub menu_uid: u32,
    pub menu_category: u32,
    pub schemes: Vec<SchemeDraft>,
    pub selected_index: usize,
    original: Vec<SchemeDraft>,
    /// Text shown in the prosthetic multi-hit lock field, in seconds.
    tool_lock_text: String,
    tool_lock_original_text: String,
    tool_lock_override: bool,
    pub tool_lock_active: bool,
    tool_lock_replace_on_type: bool,
    /// Global combo-window inputs (pair / first-middle / middle-tail), seconds.
    pub windows: [WindowField; WINDOW_FIELD_COUNT],
    /// Keybind profiles on disk and the one currently highlighted.
    pub profiles: Vec<String>,
    pub profile_selected: usize,
    /// File name of the keybind file the game currently reads.
    pub active_file: String,
    /// Text input used when creating a new profile (empty = automatic name).
    profile_name_text: String,
    profile_name_active: bool,
    pub modal: Option<Modal>,
    pub snapshot: BindingSnapshot,
}

impl Editor {
    pub fn new(uid: u32, snapshot: BindingSnapshot) -> Option<Editor> {
        let category = crate::bindings::category_for_uid(uid)?;
        let name = snapshot
            .name(uid)
            .filter(|name| {
                uid != ASHINA_SIDESTEP
                    || !matches!(*name, "苇名·侧身" | "苇名流·侧身" | "苇名流侧身" | "Ashina Sidestep")
            })
            .or_else(|| match uid {
                ASHINA_SIDESTEP => Some(i18n::pick("苇名流·左侧身", "Ashina Left Sidestep")),
                ASHINA_RIGHT_SIDESTEP => Some(i18n::pick("苇名流·右侧身", "Ashina Right Sidestep")),
                _ => None,
            })
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("UID {uid}"));
        let existing = snapshot.entries_for_uid(uid);
        let mut schemes: Vec<SchemeDraft> = existing
            .iter()
            .map(|entry| SchemeDraft::from_keys(&entry.keys))
            .collect();
        if schemes.is_empty() {
            schemes.push(SchemeDraft::blank(BindingMode::Two));
        }
        let original = schemes.clone();
        let tool_lock_text = if category == BindingCategory::Prosthetic {
            format_tool_lock_ms(snapshot.tool_lock_ms_for(uid))
        } else {
            String::new()
        };
        let tool_lock_override = category == BindingCategory::Prosthetic && snapshot.has_tool_lock_override(uid);
        let windows = [
            WindowField::new(snapshot.combo_windows.pair_ms),
            WindowField::new(snapshot.combo_windows.stage_ms),
            WindowField::new(snapshot.combo_windows.tail_ms),
        ];
        let profiles = snapshot.profiles.clone();
        let active_file = snapshot.active_file.clone();
        let profile_selected = profiles.iter().position(|file| file == &active_file).unwrap_or(0);
        Some(Editor {
            uid,
            name,
            category,
            menu_uid: 0,
            menu_category: 0,
            schemes,
            selected_index: 0,
            original,
            tool_lock_original_text: tool_lock_text.clone(),
            tool_lock_text,
            tool_lock_override,
            tool_lock_active: false,
            tool_lock_replace_on_type: false,
            windows,
            profiles,
            profile_selected,
            active_file,
            profile_name_text: String::new(),
            profile_name_active: false,
            modal: None,
            snapshot,
        })
    }

    pub fn is_dirty(&self) -> bool {
        self.schemes != self.original
            || self.tool_lock_text != self.tool_lock_original_text
            || self.windows.iter().any(WindowField::is_dirty)
    }

    pub fn has_tool_lock_setting(&self) -> bool {
        self.category == BindingCategory::Prosthetic
    }

    pub fn tool_lock_text(&self) -> &str {
        &self.tool_lock_text
    }

    pub fn tool_lock_is_active(&self) -> bool {
        self.tool_lock_active
    }

    pub fn activate_tool_lock(&mut self) {
        if self.has_tool_lock_setting() {
            self.deactivate_windows();
            self.deactivate_profile_name();
            self.tool_lock_active = true;
            self.tool_lock_replace_on_type = true;
        }
    }

    pub fn deactivate_tool_lock(&mut self) {
        self.tool_lock_active = false;
        self.tool_lock_replace_on_type = false;
    }

    pub fn push_tool_lock_char(&mut self, value: char) {
        if !self.tool_lock_active || !self.has_tool_lock_setting() {
            return;
        }
        if !value.is_ascii_digit() && value != '.' {
            return;
        }
        if self.tool_lock_replace_on_type {
            self.tool_lock_text.clear();
            self.tool_lock_replace_on_type = false;
        }
        if value == '.' && self.tool_lock_text.contains('.') {
            return;
        }
        if self.tool_lock_text.len() >= 6 {
            return;
        }
        self.tool_lock_text.push(value);
    }

    pub fn backspace_tool_lock(&mut self) {
        if !self.tool_lock_active || !self.has_tool_lock_setting() {
            return;
        }
        if self.tool_lock_replace_on_type {
            self.tool_lock_text.clear();
            self.tool_lock_replace_on_type = false;
        } else {
            self.tool_lock_text.pop();
        }
    }

    fn tool_lock_parse_ms(&self) -> Result<u32, String> {
        let value = self.tool_lock_text.trim().trim_end_matches('s').trim();
        let secs = value.parse::<f32>().map_err(|_| {
            i18n::pick(
                "多段忍具触发时限格式无效，请输入 0–300 之间的秒数",
                "Invalid prosthetic multi-hit lock; enter seconds from 0 to 300.",
            )
            .to_string()
        })?;
        if !secs.is_finite() || !(0.0..=300.0).contains(&secs) {
            return Err(i18n::pick(
                "多段忍具触发时限格式无效，请输入 0–300 之间的秒数",
                "Invalid prosthetic multi-hit lock; enter seconds from 0 to 300.",
            )
            .to_string());
        }
        Ok((secs * 1000.0).round() as u32)
    }

    /// Returns `Some(ms)` only when this UID should receive a JSON override.
    /// Leaving the field untouched preserves CFG inheritance.
    pub fn tool_lock_save_value(&self) -> Result<Option<u32>, String> {
        if !self.has_tool_lock_setting() {
            return Ok(None);
        }
        let ms = self.tool_lock_parse_ms()?;
        let original_ms = parse_tool_lock_ms_text(&self.tool_lock_original_text).unwrap_or(ms);
        if ms != original_ms || self.tool_lock_override {
            Ok(Some(ms))
        } else {
            Ok(None)
        }
    }

    /// Index of the combo-window input that currently has keyboard focus.
    pub fn active_window(&self) -> Option<usize> {
        self.windows.iter().position(WindowField::is_active)
    }

    pub fn activate_window(&mut self, index: usize) {
        self.deactivate_tool_lock();
        self.deactivate_profile_name();
        for (i, field) in self.windows.iter_mut().enumerate() {
            if i == index {
                field.activate();
            } else {
                field.deactivate();
            }
        }
    }

    pub fn deactivate_windows(&mut self) {
        for field in &mut self.windows {
            field.deactivate();
        }
    }

    pub fn push_window_char(&mut self, value: char) {
        if let Some(index) = self.active_window() {
            self.windows[index].push_char(value);
        }
    }

    pub fn backspace_window(&mut self) {
        if let Some(index) = self.active_window() {
            self.windows[index].backspace();
        }
    }

    /// Parse the three inputs into the value persisted in the keybind JSON.
    pub fn window_save_ms(&self) -> Result<ComboWindows, String> {
        Ok(ComboWindows {
            pair_ms: self.windows[0].parse_ms()?,
            stage_ms: self.windows[1].parse_ms()?,
            tail_ms: self.windows[2].parse_ms()?,
        })
    }

    /// `Some(windows)` only when the player actually edited a window row, so an
    /// untouched save keeps following the cfg comments.
    pub fn window_save_value(&self) -> Result<Option<ComboWindows>, String> {
        let windows = self.window_save_ms()?;
        if self.windows.iter().any(WindowField::is_dirty) {
            Ok(Some(windows))
        } else {
            Ok(None)
        }
    }

    // ---- keybind profiles -------------------------------------------------

    pub fn selected_profile(&self) -> Option<&str> {
        self.profiles.get(self.profile_selected).map(String::as_str)
    }

    pub fn profile_prev(&mut self) {
        if self.profiles.is_empty() {
            return;
        }
        self.profile_selected = if self.profile_selected == 0 {
            self.profiles.len() - 1
        } else {
            self.profile_selected - 1
        };
    }

    pub fn profile_next(&mut self) {
        if self.profiles.is_empty() {
            return;
        }
        self.profile_selected = (self.profile_selected + 1) % self.profiles.len();
    }

    /// Display label for a keybind file: `默认` for the default file.
    pub fn profile_label(file: &str) -> String {
        if file == crate::bindings::KEYBIND_FILE {
            i18n::pick("默认", "Default").to_string()
        } else {
            crate::bindings::profile_suffix(file).unwrap_or(file).to_string()
        }
    }

    pub fn is_active_profile(&self, file: &str) -> bool {
        self.active_file == file
    }

    /// Refresh the profile list after a file operation.
    pub fn set_profiles(&mut self, profiles: Vec<String>, active_file: String) {
        self.profile_selected = profiles.iter().position(|file| file == &active_file).unwrap_or(0);
        self.profiles = profiles;
        self.active_file = active_file;
    }

    pub fn profile_name_is_active(&self) -> bool {
        self.profile_name_active
    }

    pub fn activate_profile_name(&mut self) {
        self.deactivate_tool_lock();
        self.deactivate_windows();
        self.profile_name_active = true;
    }

    pub fn deactivate_profile_name(&mut self) {
        self.profile_name_active = false;
    }

    pub fn profile_name_text(&self) -> &str {
        &self.profile_name_text
    }

    pub fn clear_profile_name(&mut self) {
        self.profile_name_text.clear();
    }

    pub fn push_profile_name_char(&mut self, value: char) {
        if !self.profile_name_active {
            return;
        }
        if value.is_control() || matches!(value, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            return;
        }
        if self.profile_name_text.chars().count() >= 20 {
            return;
        }
        self.profile_name_text.push(value);
    }

    pub fn backspace_profile_name(&mut self) {
        if self.profile_name_active {
            self.profile_name_text.pop();
        }
    }

    /// Suffix used when the player creates a profile: the typed name, or the
    /// next free number.
    pub fn next_profile_name(&self) -> String {
        let raw = self.profile_name_text.trim();
        if !raw.is_empty() {
            return raw.to_string();
        }
        for index in 1..1000u32 {
            let file = crate::bindings::profile_file_name(&index.to_string());
            if !self.profiles.iter().any(|name| name == &file) {
                return index.to_string();
            }
        }
        "1000".to_string()
    }

    /// Mark the current editor content as saved (after writing the JSON).
    pub fn mark_saved(&mut self) {
        self.original = self.schemes.clone();
        self.tool_lock_original_text = self.tool_lock_text.clone();
        for field in &mut self.windows {
            field.mark_saved();
        }
    }

    pub fn show_apply_profile_confirm(&mut self, name: &str) {
        let label = Self::profile_label(name);
        self.modal = Some(Modal {
            message: if i18n::is_en() {
                format!("Switch to profile \"{label}\"? Unsaved key changes will be lost.")
            } else {
                format!("切换到方案「{label}」？当前未保存的键位修改会丢失。")
            },
            buttons: vec![
                ModalButton {
                    label: i18n::pick("应用方案", "Apply").into(),
                    action: ModalAction::ApplyProfile(name.to_string()),
                },
                ModalButton {
                    label: i18n::pick("取消", "Cancel").into(),
                    action: ModalAction::Dismiss,
                },
            ],
        });
    }

    pub fn show_delete_profile_confirm(&mut self, name: &str) {
        let label = Self::profile_label(name);
        self.modal = Some(Modal {
            message: if i18n::is_en() {
                format!("Delete profile \"{label}\"? The keybinds in the game stay unchanged.")
            } else {
                format!("确定删除方案「{label}」吗？游戏内当前键位不会改变。")
            },
            buttons: vec![
                ModalButton {
                    label: i18n::pick("确认删除", "Delete").into(),
                    action: ModalAction::DeleteProfile(name.to_string()),
                },
                ModalButton {
                    label: i18n::pick("取消", "Cancel").into(),
                    action: ModalAction::Dismiss,
                },
            ],
        });
    }

    pub fn selected_scheme(&self) -> &SchemeDraft {
        &self.schemes[self.selected_index]
    }

    fn selected_scheme_mut(&mut self) -> &mut SchemeDraft {
        &mut self.schemes[self.selected_index]
    }

    pub fn mode(&self) -> BindingMode {
        self.selected_scheme().mode()
    }

    pub fn slots(&self) -> &[Option<KeyToken>] {
        &self.selected_scheme().slots
    }

    pub fn complete(&self) -> bool {
        !self.schemes.is_empty() && self.schemes.iter().all(SchemeDraft::complete)
    }

    #[cfg(test)]
    pub fn selected_keys(&self) -> Vec<KeyToken> {
        self.selected_scheme().keys()
    }

    pub fn all_keys(&self) -> Vec<Vec<KeyToken>> {
        self.schemes.iter().map(SchemeDraft::keys).collect()
    }

    pub fn scheme_label(&self, index: usize) -> String {
        let Some(scheme) = self.schemes.get(index) else {
            return String::new();
        };
        if scheme.slots.iter().all(Option::is_none) {
            return i18n::pick("未配置", "Unassigned").to_string();
        }
        scheme
            .slots
            .iter()
            .map(|slot| {
                slot.map(i18n::key_label)
                    .unwrap_or_else(|| i18n::pick("未配置", "Unassigned"))
            })
            .collect::<Vec<_>>()
            .join("-")
    }

    fn mode_position(&self) -> Option<usize> {
        legal_modes(self.category).iter().position(|mode| *mode == self.mode())
    }

    pub fn mode_can_prev(&self) -> bool {
        self.mode_position().is_some_and(|index| index > 0)
    }

    pub fn mode_can_next(&self) -> bool {
        self.mode_position()
            .is_some_and(|index| index + 1 < legal_modes(self.category).len())
    }

    /// `<`: move to the previous legal mode. Combat arts switch between
    /// two-key and three-key triggers; prosthetics between single, two and three.
    pub fn mode_prev(&mut self) {
        let Some(index) = self.mode_position() else {
            return;
        };
        if index > 0 {
            let target = legal_modes(self.category)[index - 1];
            self.request_mode(target);
        }
    }

    /// `>`: move to the next legal mode. In both editors the three-key mode
    /// follows (sits to the right of) the two-key mode.
    pub fn mode_next(&mut self) {
        let Some(index) = self.mode_position() else {
            return;
        };
        if index + 1 < legal_modes(self.category).len() {
            let target = legal_modes(self.category)[index + 1];
            self.request_mode(target);
        }
    }

    pub fn request_mode(&mut self, mode: BindingMode) {
        if mode == self.mode() {
            return;
        }
        let dropped_keys = self
            .selected_scheme()
            .slots
            .iter()
            .skip(mode.slot_count())
            .any(Option::is_some);
        if !dropped_keys {
            self.apply_mode(mode);
            return;
        }
        self.modal = Some(Modal {
            message: if i18n::is_en() {
                format!(
                    "Switching to {} mode will clear the extra key(s). Continue?",
                    mode.label()
                )
            } else {
                format!("切换为{}后，多出的键位将被清空，是否继续？", mode.label())
            },
            buttons: vec![
                ModalButton {
                    label: i18n::pick("确认切换", "Switch").into(),
                    action: ModalAction::ApplyMode(mode),
                },
                ModalButton {
                    label: i18n::pick("取消", "Cancel").into(),
                    action: ModalAction::Dismiss,
                },
            ],
        });
    }

    pub fn apply_mode(&mut self, mode: BindingMode) {
        if mode == self.mode() || !legal_modes(self.category).contains(&mode) {
            return;
        }
        self.selected_scheme_mut().slots.resize(mode.slot_count(), None);
        if mode == BindingMode::Single && self.slots()[0].is_some_and(|k| !k.is_prosthetic()) {
            self.selected_scheme_mut().slots[0] = None;
        }
    }

    pub fn select_scheme(&mut self, index: usize) {
        if index < self.schemes.len() {
            self.selected_index = index;
        }
    }

    pub fn add_scheme(&mut self) {
        self.schemes.push(SchemeDraft::blank(self.mode()));
        self.selected_index = self.schemes.len() - 1;
    }

    pub fn request_delete_scheme(&mut self) {
        let label = self.scheme_label(self.selected_index);
        self.modal = Some(Modal {
            message: if i18n::is_en() {
                format!("Delete the selected scheme \"{label}\"?")
            } else {
                format!("确定删除选中的键位「{label}」吗？")
            },
            buttons: vec![
                ModalButton {
                    label: i18n::pick("确认删除", "Delete").into(),
                    action: ModalAction::DeleteSelectedScheme,
                },
                ModalButton {
                    label: i18n::pick("取消", "Cancel").into(),
                    action: ModalAction::Dismiss,
                },
            ],
        });
    }

    pub fn delete_selected_scheme(&mut self) {
        if self.schemes.is_empty() {
            return;
        }
        let mode = self.mode();
        self.schemes.remove(self.selected_index);
        if self.schemes.is_empty() {
            self.schemes.push(SchemeDraft::blank(mode));
            self.selected_index = 0;
        } else if self.selected_index >= self.schemes.len() {
            self.selected_index = self.schemes.len() - 1;
        }
    }

    pub(super) fn replace_key(&mut self, index: usize, key: KeyToken) {
        if index >= self.slots().len()
            || (key.is_prosthetic() && (!self.has_tool_lock_setting() || index + 1 != self.slots().len()))
            || (self.slots().len() == 1 && !key.is_prosthetic())
        {
            return;
        }
        let prior = self.slots()[index];
        self.selected_scheme_mut().slots[index] = Some(key);
        self.check_after_edit(index);
        if self.slots()[index].is_none() {
            self.selected_scheme_mut().slots[index] = prior;
        }
    }

    pub(super) fn adjust_window(&mut self, index: usize, step: i32) {
        let Some(field) = self.windows.get_mut(index) else {
            return;
        };
        let Ok(ms) = field.parse_ms() else {
            self.show_message(&window_error());
            return;
        };
        field.text = format_window_ms((ms as i32 + step * 50).clamp(10, 5000) as u32);
    }

    pub fn click_slot(&mut self, index: usize) {
        if let Some(slot) = self.selected_scheme_mut().slots.get_mut(index) {
            if slot.is_some() {
                *slot = None;
            }
        }
    }

    #[cfg(test)]
    pub fn click_key(&mut self, token: KeyToken) {
        let mode = self.mode();
        if self.selected_scheme().slots.iter().all(Option::is_some) {
            self.show_message(i18n::pick(
                "键位已满，请点击配置区键位去移除。",
                "Key slots are full. Click a slot in the configuration area to remove it.",
            ));
            return;
        }
        if self.category == BindingCategory::CombatArt && token.is_prosthetic() {
            self.show_message(i18n::pick(
                "流派招式不能使用忍具键/忍具切换键。",
                "Combat arts cannot use Use Tool or Switch Tool keys.",
            ));
            return;
        }
        if token.is_prosthetic() && mode != BindingMode::Single {
            let tail_index = mode.slot_count() - 1;
            if self.selected_scheme().slots[..tail_index].iter().any(Option::is_none) {
                self.show_message(i18n::pick(
                    "忍具键/忍具切换键只能作为尾键。",
                    "Use Tool / Switch Tool can only be the tail key.",
                ));
                return;
            }
            self.selected_scheme_mut().slots[tail_index] = Some(token);
            self.check_after_edit(tail_index);
            return;
        }
        if mode == BindingMode::Single && !token.is_prosthetic() {
            return;
        }
        if let Some(index) = self.selected_scheme().slots.iter().position(Option::is_none) {
            self.selected_scheme_mut().slots[index] = Some(token);
            self.check_after_edit(index);
        } else {
            self.show_message(i18n::pick(
                "键位已满，请点击配置区键位去移除。",
                "Key slots are full. Click a slot in the configuration area to remove it.",
            ));
        }
    }

    /// Validate the selected scheme after an edit. Invalid shapes roll back
    /// only the slot that was just clicked. Cross-UID conflicts are intentionally
    /// deferred to save so the overwrite/cancel dialog can handle them.
    fn check_after_edit(&mut self, clicked_index: usize) {
        let selected = self.selected_index;
        let scheme = &self.schemes[selected];
        if !scheme.complete() {
            return;
        }
        let keys = scheme.keys();
        let duplicate = self
            .schemes
            .iter()
            .enumerate()
            .any(|(index, other)| index != selected && other.complete() && other.keys() == keys);
        if duplicate {
            if let Some(slot) = self.schemes[selected].slots.get_mut(clicked_index) {
                *slot = None;
            }
            self.show_message(&i18n::validation_error(BindingValidationError::DuplicateScheme));
            return;
        }

        if let Err(error) = self.snapshot.validate_candidate(self.uid, &keys) {
            if error == BindingValidationError::Occupied {
                return;
            }
            if let Some(slot) = self.schemes[selected].slots.get_mut(clicked_index) {
                *slot = None;
            }
            self.show_message(&i18n::validation_error(error));
        }
    }

    pub fn show_message(&mut self, message: &str) {
        self.modal = Some(Modal {
            message: message.into(),
            buttons: vec![ModalButton {
                label: i18n::pick("确定", "OK").into(),
                action: ModalAction::Dismiss,
            }],
        });
    }

    pub fn show_overwrite_confirm(&mut self, conflict_names: &str, schemes: Vec<Vec<KeyToken>>) {
        self.modal = Some(Modal {
            message: if i18n::is_en() {
                format!(
                    "The following keys are already used by \"{conflict_names}\".\nThe conflicting scheme(s) will be removed if you overwrite. Continue?"
                )
            } else {
                format!("当前键位已被「{conflict_names}」占用。\n覆盖后仅会清除冲突的键位，是否继续？")
            },
            buttons: vec![
                ModalButton {
                    label: i18n::pick("覆盖原键位", "Overwrite").into(),
                    action: ModalAction::OverwriteAndSave(schemes),
                },
                ModalButton {
                    label: i18n::pick("取消", "Cancel").into(),
                    action: ModalAction::Dismiss,
                },
            ],
        });
    }

    pub fn take_modal_action(&mut self, button_index: usize) -> Option<ModalAction> {
        let action = self.modal.as_ref()?.buttons.get(button_index)?.action.clone();
        self.modal = None;
        Some(action)
    }
}

fn format_tool_lock_ms(ms: u32) -> String {
    let mut text = format!("{:.3}", ms as f32 / 1000.0);
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

fn parse_tool_lock_ms_text(text: &str) -> Option<u32> {
    let value = text.trim().trim_end_matches('s').trim();
    let secs = value.parse::<f32>().ok()?;
    if !secs.is_finite() || !(0.0..=300.0).contains(&secs) {
        return None;
    }
    Some((secs * 1000.0).round() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::{BindingEntry, BindingSnapshot};
    use std::collections::HashMap;

    fn snapshot_with(uid: u32, schemes: Vec<Vec<KeyToken>>) -> BindingSnapshot {
        let mut names = HashMap::new();
        names.insert(uid, "测试技能".to_string());
        BindingSnapshot {
            entries: schemes.into_iter().map(|keys| BindingEntry { uid, keys }).collect(),
            names,
            tool_lock_ms: Default::default(),
            tool_lock_override_ms: Default::default(),
            combo_windows: ComboWindows::default(),
            active_file: crate::bindings::KEYBIND_FILE.to_string(),
            profiles: Vec::new(),
        }
    }

    fn editor(uid: u32, keys: Vec<KeyToken>) -> Editor {
        Editor::new(uid, snapshot_with(uid, vec![keys])).unwrap()
    }

    fn editor_multi(uid: u32, schemes: Vec<Vec<KeyToken>>) -> Editor {
        Editor::new(uid, snapshot_with(uid, schemes)).unwrap()
    }

    #[test]
    fn editor_prefills_existing_json_binding() {
        let e = editor(7100, vec![KeyToken::Interact, KeyToken::Attack]);
        assert_eq!(e.slots(), &[Some(KeyToken::Interact), Some(KeyToken::Attack)]);
        assert_eq!(e.selected_index, 0);
    }

    #[test]
    fn editor_loads_all_schemes_and_selects_first() {
        let e = editor_multi(
            7100,
            vec![
                vec![KeyToken::Interact, KeyToken::Attack],
                vec![KeyToken::Block, KeyToken::Attack],
            ],
        );
        assert_eq!(e.schemes.len(), 2);
        assert_eq!(e.selected_index, 0);
        assert_eq!(e.scheme_label(0), "交互-攻击");
        assert_eq!(e.scheme_label(1), "防御-攻击");
    }

    #[test]
    fn selecting_a_scheme_does_not_mark_dirty() {
        let mut e = editor_multi(
            7100,
            vec![
                vec![KeyToken::Interact, KeyToken::Attack],
                vec![KeyToken::Block, KeyToken::Attack],
            ],
        );
        e.select_scheme(1);
        assert_eq!(e.selected_index, 1);
        assert!(!e.is_dirty());
        assert_eq!(e.slots(), &[Some(KeyToken::Block), Some(KeyToken::Attack)]);
    }

    #[test]
    fn adding_scheme_selects_blank_scheme_and_marks_dirty() {
        let mut e = editor_multi(70500, vec![vec![KeyToken::ProstheticUse]]);
        e.add_scheme();
        assert_eq!(e.schemes.len(), 2);
        assert_eq!(e.selected_index, 1);
        assert_eq!(e.mode(), BindingMode::Single);
        assert_eq!(e.slots(), &[None]);
        assert!(e.is_dirty());
    }

    #[test]
    fn deleting_last_scheme_keeps_one_blank_scheme() {
        let mut e = editor(7100, vec![KeyToken::Interact, KeyToken::Attack]);
        e.delete_selected_scheme();
        assert_eq!(e.schemes.len(), 1);
        assert_eq!(e.selected_index, 0);
        assert_eq!(e.mode(), BindingMode::Two);
        assert_eq!(e.slots(), &[None, None]);
        assert!(e.is_dirty());
    }

    #[test]
    fn deleting_selected_scheme_selects_nearest_remaining() {
        let mut e = editor_multi(
            7100,
            vec![
                vec![KeyToken::Interact, KeyToken::Attack],
                vec![KeyToken::Block, KeyToken::Attack],
            ],
        );
        e.select_scheme(1);
        e.delete_selected_scheme();
        assert_eq!(e.schemes.len(), 1);
        assert_eq!(e.selected_index, 0);
    }

    #[test]
    fn removing_a_slot_keeps_other_slots() {
        let mut e = editor(7100, vec![KeyToken::Interact, KeyToken::Attack]);
        e.click_slot(0);
        assert_eq!(e.slots(), &[None, Some(KeyToken::Attack)]);
        e.click_key(KeyToken::Block);
        assert_eq!(e.slots(), &[Some(KeyToken::Block), Some(KeyToken::Attack)]);
    }

    #[test]
    fn prosthetic_tail_key_cannot_fill_first_slot() {
        let mut e = editor(70500, vec![KeyToken::Up, KeyToken::ProstheticUse]);
        e.click_slot(0);
        e.click_slot(1);
        e.click_key(KeyToken::ProstheticUse);
        assert_eq!(e.slots(), &[None, None]);
        assert_eq!(
            e.modal.as_ref().unwrap().message,
            i18n::pick(
                "忍具键/忍具切换键只能作为尾键。",
                "Use Tool / Switch Tool can only be the tail key.",
            )
        );
    }

    #[test]
    fn mode_switch_is_directional_and_requires_confirmation() {
        let mut e = editor(70500, vec![KeyToken::Up, KeyToken::ProstheticUse]);
        e.mode_next();
        assert_eq!(e.mode(), BindingMode::Three);
        assert_eq!(e.slots().len(), 3);
        e.mode_prev();
        assert_eq!(e.mode(), BindingMode::Two);
        e.mode_prev();
        assert_eq!(e.mode(), BindingMode::Two);
        assert!(e.modal.is_some());
        match e.take_modal_action(0) {
            Some(ModalAction::ApplyMode(mode)) => e.apply_mode(mode),
            other => panic!("unexpected modal action: {other:?}"),
        }
        assert_eq!(e.mode(), BindingMode::Single);
        assert_eq!(e.slots().len(), 1);
        e.mode_prev();
        assert_eq!(e.mode(), BindingMode::Single);
        e.mode_next();
        assert_eq!(e.mode(), BindingMode::Two);
        e.mode_next();
        assert_eq!(e.mode(), BindingMode::Three);
    }

    #[test]
    fn prosthetic_three_key_mode_uses_first_middle_tail_slots() {
        let mut e = editor(70500, vec![KeyToken::Up, KeyToken::ProstheticUse]);
        e.mode_next();
        assert_eq!(e.mode(), BindingMode::Three);
        e.click_slot(0);
        e.click_slot(1);
        e.click_key(KeyToken::Block);
        e.click_key(KeyToken::Attack);
        e.click_key(KeyToken::ProstheticUse);
        assert_eq!(
            e.slots(),
            &[
                Some(KeyToken::Block),
                Some(KeyToken::Attack),
                Some(KeyToken::ProstheticUse)
            ]
        );
        assert!(e.complete());
    }

    #[test]
    fn combat_art_three_key_mode_is_right_of_two_key_mode() {
        let mut e = editor(7100, vec![KeyToken::Interact, KeyToken::Attack]);
        assert_eq!(e.mode(), BindingMode::Two);
        assert!(e.mode_can_next());
        assert!(!e.mode_can_prev());

        e.mode_next();
        assert_eq!(e.mode(), BindingMode::Three);
        assert_eq!(e.slots().len(), 3);
        assert_eq!(e.slots()[2], None);
        e.click_key(KeyToken::Block);
        assert_eq!(
            e.slots(),
            &[Some(KeyToken::Interact), Some(KeyToken::Attack), Some(KeyToken::Block)]
        );

        // Dropping the third key requires confirmation.
        e.mode_prev();
        assert_eq!(e.mode(), BindingMode::Three);
        assert!(e.modal.is_some());
        match e.take_modal_action(0) {
            Some(ModalAction::ApplyMode(mode)) => e.apply_mode(mode),
            other => panic!("unexpected modal action: {other:?}"),
        }
        assert_eq!(e.mode(), BindingMode::Two);
        assert_eq!(e.slots().len(), 2);
    }

    #[test]
    fn adding_scheme_in_three_key_mode_keeps_three_slots() {
        let mut e = editor(7100, vec![KeyToken::Interact, KeyToken::Attack]);
        e.mode_next();
        e.add_scheme();
        assert_eq!(e.mode(), BindingMode::Three);
        assert_eq!(e.slots(), &[None, None, None]);
    }

    #[test]
    fn prosthetic_editor_rejects_invalid_multi_hit_lock() {
        let mut e = editor(70500, vec![KeyToken::Interact, KeyToken::ProstheticUse]);
        e.activate_tool_lock();
        for ch in "301".chars() {
            e.push_tool_lock_char(ch);
        }
        assert!(e.tool_lock_save_value().is_err());
    }

    #[test]
    fn profile_selection_cycles_and_name_input_filters_characters() {
        let mut snap = snapshot_with(7100, vec![vec![KeyToken::Interact, KeyToken::Attack]]);
        snap.profiles = vec![
            crate::bindings::KEYBIND_FILE.to_string(),
            "battle_instinct_keybinds1.json".to_string(),
            "battle_instinct_keybinds2.json".to_string(),
        ];
        snap.active_file = "battle_instinct_keybinds2.json".to_string();
        let mut e = Editor::new(7100, snap).unwrap();
        assert_eq!(e.selected_profile(), Some("battle_instinct_keybinds2.json"));
        e.profile_next();
        assert_eq!(e.selected_profile(), Some(crate::bindings::KEYBIND_FILE));
        e.profile_prev();
        assert_eq!(e.selected_profile(), Some("battle_instinct_keybinds2.json"));
        assert_eq!(Editor::profile_label(crate::bindings::KEYBIND_FILE), "默认");
        assert!(e.is_active_profile("battle_instinct_keybinds2.json"));

        e.activate_profile_name();
        assert!(e.profile_name_is_active());
        for ch in "主号/b:?主号".chars() {
            e.push_profile_name_char(ch);
        }
        assert_eq!(e.profile_name_text(), "主号b主号");
        e.backspace_profile_name();
        assert_eq!(e.profile_name_text(), "主号b主");
        assert_eq!(e.next_profile_name(), "主号b主");
        e.clear_profile_name();
        assert_eq!(e.next_profile_name(), "3");
    }

    #[test]
    fn applying_a_profile_requires_confirmation_when_dirty() {
        let mut e = editor(7100, vec![KeyToken::Interact, KeyToken::Attack]);
        e.activate_tool_lock();
        e.activate_window(0);
        e.push_window_char('0');
        assert!(e.is_dirty());
        e.show_apply_profile_confirm("方案1");
        let modal = e.modal.as_ref().unwrap();
        assert!(matches!(modal.buttons[0].action, ModalAction::ApplyProfile(_)));
        assert!(matches!(modal.buttons[1].action, ModalAction::Dismiss));

        e.modal = None;
        e.show_delete_profile_confirm("方案1");
        assert!(matches!(
            e.modal.as_ref().unwrap().buttons[0].action,
            ModalAction::DeleteProfile(_)
        ));
    }

    #[test]
    fn combo_window_inputs_reject_out_of_range_values() {
        let mut e = editor(7100, vec![KeyToken::Interact, KeyToken::Attack]);
        e.activate_window(0);
        for ch in "5.01".chars() {
            e.push_window_char(ch);
        }
        assert!(e.window_save_ms().is_err());

        let mut e = editor(7100, vec![KeyToken::Interact, KeyToken::Attack]);
        e.activate_window(0);
        for ch in "0.001".chars() {
            e.push_window_char(ch);
        }
        assert!(e.window_save_ms().is_err());
    }

    #[test]
    fn invalid_tail_reports_specific_error_not_occupied() {
        let mut e = editor(70500, vec![KeyToken::Interact, KeyToken::ProstheticUse]);
        e.click_slot(1);
        e.click_key(KeyToken::Up);
        assert_eq!(e.modal.as_ref().unwrap().message, "忍具尾键不支持该键位");
        assert_eq!(e.slots(), &[Some(KeyToken::Interact), None]);
    }

    #[test]
    fn occupied_conflict_is_deferred_until_save() {
        let mut e = editor(7100, vec![KeyToken::Interact, KeyToken::Attack]);
        e.snapshot.entries.push(BindingEntry {
            uid: 5200,
            keys: vec![KeyToken::Block, KeyToken::Attack],
        });
        e.click_slot(0);
        e.click_key(KeyToken::Block);
        assert!(e.modal.is_none());
        assert_eq!(e.slots(), &[Some(KeyToken::Block), Some(KeyToken::Attack)]);
        assert_eq!(
            e.snapshot.validate_candidate(e.uid, &e.selected_keys()).unwrap_err(),
            BindingValidationError::Occupied
        );
    }

    #[test]
    fn duplicate_scheme_inside_skill_is_rejected_immediately() {
        let mut e = editor_multi(
            7100,
            vec![
                vec![KeyToken::Interact, KeyToken::Attack],
                vec![KeyToken::Block, KeyToken::Attack],
            ],
        );
        e.select_scheme(1);
        e.click_slot(0);
        e.click_key(KeyToken::Interact);
        assert_eq!(e.slots(), &[None, Some(KeyToken::Attack)]);
        assert_eq!(e.modal.as_ref().unwrap().message, "该技能内存在重复键位");
    }

    #[test]
    fn overwrite_modal_has_confirm_and_cancel_only() {
        let mut e = editor(7100, vec![KeyToken::Interact, KeyToken::Attack]);
        e.show_overwrite_confirm("other", vec![vec![KeyToken::Interact, KeyToken::Interact]]);
        let modal = e.modal.as_ref().unwrap();
        assert_eq!(modal.buttons.len(), 2);
        assert_eq!(modal.buttons[0].label, "覆盖原键位");
        assert_eq!(modal.buttons[1].label, "取消");
        match &modal.buttons[0].action {
            ModalAction::OverwriteAndSave(keys) => {
                assert_eq!(keys, &vec![vec![KeyToken::Interact, KeyToken::Interact]]);
            }
            other => panic!("unexpected modal action: {other:?}"),
        }
    }

    #[test]
    fn delete_prompt_has_confirm_and_cancel_actions() {
        let mut e = editor(7100, vec![KeyToken::Interact, KeyToken::Attack]);
        e.request_delete_scheme();
        let modal = e.modal.as_ref().unwrap();
        assert_eq!(modal.buttons.len(), 2);
        assert!(matches!(modal.buttons[0].action, ModalAction::DeleteSelectedScheme));
        assert!(matches!(modal.buttons[1].action, ModalAction::Dismiss));
    }

    #[test]
    fn full_slots_show_required_message() {
        let mut e = editor(7100, vec![KeyToken::Interact, KeyToken::Attack]);
        e.click_key(KeyToken::Block);
        assert_eq!(
            e.modal.as_ref().unwrap().message,
            i18n::pick(
                "键位已满，请点击配置区键位去移除。",
                "Key slots are full. Click a slot in the configuration area to remove it.",
            )
        );
    }

    #[test]
    fn incomplete_binding_is_not_saveable() {
        let mut e = editor(7100, vec![KeyToken::Interact, KeyToken::Attack]);
        e.click_slot(1);
        assert!(!e.complete());
    }
}
