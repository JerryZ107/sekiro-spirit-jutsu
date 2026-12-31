//! Combat-art feature primitives.
//!
//! UID aliases, fallback tables and the swap-out countdown live here, separated
//! from the input orchestration in `core.rs`. This mirrors the upstream
//! dec32/sekiro-battle-instinct layout, where `game.rs` owns IDs and `core.rs`
//! owns only the per-tick decisions.

use crate::{
    action::{ATTACK, BLOCK, CROUCH, DODGE, GRAPPLE, INTERACT, JUMP, SPRINT},
    frame::Frames,
    game::{self, COMBAT_ART_SLOT, ID, ItemID, UID},
    input::{ArtCombo, ArtToken, ComboWindow},
};

// Combat-art injection timing (frames at 60 fps; Frames/actual conversion is
// applied by the caller where needed).
pub const BLOCK_INJECTION_DURATION: u8 = 10;
/// Pause the synthetic art input for two frames after the slot swap settle,
/// then inject BLOCK+ATTACK directly.
pub const ART_INPUT_PAUSE_DURATION: u8 = 2;
pub const ATTACK_SUPRESSION_DURATION: u8 = 4;
pub const SLOT_SWAP_SETTLE_DURATION: u8 = 6;

// UIDs for vanilla combat arts with special swap-out timing/fallbacks.
pub const ASHINA_CROSS: UID = 5500;
pub const FLOATING_PASSAGE: UID = 5600;
pub const NIGHTJAR_REVERSAL: UID = 7000;

pub fn passage_to_reversal(from: Option<UID>, to: UID) -> bool {
    from == Some(FLOATING_PASSAGE) && to == NIGHTJAR_REVERSAL
}
pub const ONE_MIND: UID = 6100;
pub const SAKURA_DANCE: UID = 7700;
pub const ICHIMONJI: UID = 5300;
pub const ICHIMONJI_DOUBLE: UID = 7100;
pub const PRAYING_STRIKES: UID = 5900;
pub const PRAYING_STRIKES_EXORCISM: UID = 7500;
pub const SENPO_LEAPING_KICKS: UID = 5800;
pub const HIGH_MONK: UID = 7400;
pub const SHADOWRUSH: UID = 6000;
pub const SHADOWFALL: UID = 7600;
pub const MORTAL_DRAW: UID = 5700;
pub const EMPOWERED_MORTAL_DRAW: UID = 7300;

/// Fallback UID if the upgraded art is not owned by the current save.
pub fn art_fallback(uid: UID) -> Option<UID> {
    match uid {
        ICHIMONJI_DOUBLE => Some(ICHIMONJI),
        PRAYING_STRIKES_EXORCISM => Some(PRAYING_STRIKES),
        HIGH_MONK => Some(SENPO_LEAPING_KICKS),
        SHADOWFALL => Some(SHADOWRUSH),
        EMPOWERED_MORTAL_DRAW => Some(MORTAL_DRAW),
        _ => None,
    }
}

/// Cooldown/timing table for arts that need a settle window after swapping.
pub trait CombatArt: Sized {
    fn is_sheathed(self) -> bool;
    fn swapout_cooldown(self) -> Frames;
}

impl CombatArt for UID {
    fn is_sheathed(self) -> bool {
        matches!(self, ASHINA_CROSS | ONE_MIND)
    }

    fn swapout_cooldown(self) -> Frames {
        let frames = match self {
            ASHINA_CROSS => 75,
            ONE_MIND => 240,
            SAKURA_DANCE => 60,
            _ => 0,
        };
        Frames::standard(frames)
    }
}

impl CombatArt for Option<UID> {
    fn is_sheathed(self) -> bool {
        self.map(CombatArt::is_sheathed).unwrap_or(false)
    }

    fn swapout_cooldown(self) -> Frames {
        self.map(CombatArt::swapout_cooldown).unwrap_or(Frames::standard(0))
    }
}

/// Small frame countdown used by the combat-art settle logic. Keeping it here
/// avoids allocating and makes the countdown state part of the feature rather
/// than the global `Mod` state.
pub struct Countdown {
    value: u16,
    running: bool,
}

impl Countdown {
    pub const fn zero() -> Countdown {
        Countdown {
            value: 0,
            running: false,
        }
    }

    pub fn new(value: Frames) -> Countdown {
        Countdown {
            value: value.as_actual(),
            running: false,
        }
    }

    pub fn count(&mut self) {
        self.value -= 1;
        self.running = true;
    }

    pub fn count_on(&mut self, cond: bool) {
        if cond || self.running {
            self.count();
        }
    }

    pub fn is_done(&self) -> bool {
        self.value == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn same_slot_never_writes_even_during_protection() {
        let item = ItemID::new(15).unwrap();
        let mut req = PendingEquip::new(ICHIMONJI, item);
        assert_eq!(
            req.poll(false, false, || Some(item), || panic!(), |_| panic!()),
            EquipResult::Ready { swapped: false }
        );
        assert_eq!(ICHIMONJI.swapout_cooldown().as_standard(), 0);
        for uid in [SAKURA_DANCE, ONE_MIND, ASHINA_CROSS] {
            assert!(uid.swapout_cooldown().as_standard() > 0);
        }
    }

    #[test]
    fn normal_equip_wins_even_inside_special_window() {
        let item = ItemID::new(15).unwrap();
        let mut req = PendingEquip::new(ICHIMONJI, item);
        let slot = Cell::new(None);
        let result = req.poll(
            false,
            true,
            || slot.get(),
            || panic!(),
            |force| {
                assert!(!force);
                slot.set(Some(item));
            },
        );
        assert_eq!(result, EquipResult::Ready { swapped: true });
    }

    #[test]
    fn passage_releases_before_any_write_then_requires_stable_flags_to_force() {
        let item = ItemID::new(15).unwrap();
        let mut req = PendingEquip::from_slot(Some(FLOATING_PASSAGE), NIGHTJAR_REVERSAL, item);
        for _ in 0..3 {
            assert_eq!(
                req.poll(true, true, || None, || panic!(), |_| panic!()),
                EquipResult::Wait
            );
        }
        let slot = Cell::new(None);
        let ok = Some((1, 1));
        for (tick, flags) in [ok, ok, Some((0, 0)), ok, ok, ok].into_iter().enumerate() {
            let result = req.poll(
                true,
                true,
                || slot.get(),
                || flags,
                |force| {
                    if force {
                        assert_eq!(tick, 5);
                        slot.set(Some(item));
                    }
                },
            );
            assert_eq!(
                result,
                if tick == 5 {
                    EquipResult::Ready { swapped: true }
                } else {
                    EquipResult::Wait
                }
            );
        }
    }

    #[test]
    fn passage_timeout_never_forces_busy_or_unreadable_slot() {
        let item = ItemID::new(15).unwrap();
        for flags in [None, Some((0, 0))] {
            let mut req = PendingEquip::from_slot(Some(FLOATING_PASSAGE), NIGHTJAR_REVERSAL, item);
            for tick in 1..=33 {
                let result = req.poll(true, false, || None, || flags, |force| assert!(!force));
                assert_eq!(
                    result,
                    if tick == 33 {
                        EquipResult::Cancel
                    } else {
                        EquipResult::Wait
                    }
                );
            }
        }
        assert!(!passage_to_reversal(Some(NIGHTJAR_REVERSAL), FLOATING_PASSAGE));
        assert!(!passage_to_reversal(Some(FLOATING_PASSAGE), ICHIMONJI));
    }

    #[test]
    fn combo_prefix_busy_does_not_block_switch() {
        for (cooldown_done, flags, attempts) in [
            (true, Some((0, 0)), 1),
            (true, None, 1),
            (false, Some((1, 0)), 3),
            (false, Some((0, 1)), 3),
            (false, Some((0, 0)), 6),
            (false, None, 6),
        ] {
            let item = ItemID::new(15).unwrap();
            let mut req = PendingEquip::new(ICHIMONJI, item);
            let slot = Cell::new(None);
            for n in 1..=attempts {
                let result = req.poll(
                    cooldown_done,
                    true,
                    || slot.get(),
                    || flags,
                    |force| {
                        if force {
                            assert_eq!(n, attempts);
                            slot.set(Some(item));
                        }
                    },
                );
                assert_eq!(
                    result,
                    if n == attempts {
                        EquipResult::Ready { swapped: true }
                    } else {
                        EquipResult::Wait
                    }
                );
            }
        }
    }

    #[test]
    fn failed_force_waits_for_readback_without_repeated_writes() {
        let item = ItemID::new(15).unwrap();
        let mut req = PendingEquip::new(ICHIMONJI, item);
        let mut writes = Vec::new();
        for _ in 0..3 {
            assert_eq!(
                req.poll(true, false, || None, || None, |force| writes.push(force)),
                EquipResult::Wait
            );
        }
        assert_eq!(writes, [false, true]);
        assert_eq!(
            req.poll(true, false, || Some(item), || panic!(), |_| panic!()),
            EquipResult::Ready { swapped: true }
        );
    }

    #[test]
    fn busy_resets_safe_streak_but_cannot_extend_deadline() {
        let mut req = PendingEquip::new(ICHIMONJI, ItemID::new(15).unwrap());
        let mut writes = Vec::new();
        let ok = Some((1, 0));
        for flags in [ok, ok, None, ok, ok, None] {
            assert_eq!(
                req.poll(false, true, || None, || flags, |force| writes.push(force)),
                EquipResult::Wait
            );
        }
        assert_eq!(writes, [false, false, false, false, false, false, true]);
        for _ in 0..5 {
            assert_eq!(
                req.poll(false, false, || None, || panic!(), |_| panic!()),
                EquipResult::Wait
            );
        }
        assert_eq!(
            req.poll(false, false, || None, || panic!(), |_| panic!()),
            EquipResult::Cancel
        );
    }

    #[test]
    fn stale_tap_expires_and_cancel_clears_equip_and_attack() {
        let mut state = CombatArtState::new(Frames::standard(18), Frames::standard(18), Frames::standard(60));
        let mut req = PendingEquip::new(ICHIMONJI, ItemID::new(15).unwrap());
        req.tap_left = 1;
        assert_eq!(
            req.poll(false, true, || None, || None, |force| assert!(!force)),
            EquipResult::Wait
        );
        assert_eq!(
            req.poll(true, true, || panic!(), || panic!(), |_| panic!()),
            EquipResult::Cancel
        );
        state.pending_equip = Some(req);
        state.arm_combo_fire(ArtToken::Attack, false);
        state.attack_delay = 5;
        state.clear_fire();
        assert!(!state.fire_busy());
        assert!(state.confirmed_item.is_none());
    }

    #[test]
    fn injection_checks_slot_and_arms_cooldown_only_on_first_attack() {
        let mut state = CombatArtState::new(Frames::standard(18), Frames::standard(18), Frames::standard(60));
        let item = ItemID::new(15).unwrap();
        state.arm_combo_fire(ArtToken::Attack, true);
        state.pending_equip = Some(PendingEquip::new(SAKURA_DANCE, item));
        assert!(!state.allow_injection(Some(item)));
        state.pending_equip = None;
        state.cur_art = Some(SAKURA_DANCE);
        state.confirmed_item = Some(item);
        state.attack_delay = 1;
        assert!(!state.allow_injection(Some(item)));
        assert!(state.swapout_countdown.is_done());
        state.attack_delay = 0;
        assert!(state.allow_injection(Some(item)));
        assert!(!state.swapout_countdown.is_done());
        state.swapout_countdown.count_on(true);
        let left = state.swapout_countdown.value;
        assert!(state.allow_injection(Some(item)));
        assert_eq!(state.swapout_countdown.value, left);
        assert!(!state.allow_injection(ItemID::new(16)));
        assert!(!state.fire_busy());
    }

    #[test]
    fn countdown_starts_idle_and_runs_to_zero() {
        let mut countdown = Countdown::new(Frames::standard(3));
        assert!(!countdown.is_done());
        countdown.count_on(true);
        countdown.count_on(true);
        countdown.count_on(true);
        assert!(countdown.is_done());
    }

    #[test]
    fn combo_mask_includes_sprint_dodge_companion() {
        assert_eq!(
            combo_action_mask(ArtCombo::pair(ArtToken::Block, ArtToken::Sprint)),
            BLOCK | SPRINT | DODGE
        );
        assert_eq!(
            combo_action_mask(ArtCombo::pair(ArtToken::Block, ArtToken::Attack)),
            BLOCK | ATTACK
        );
        assert_eq!(
            combo_action_mask(ArtCombo::triple(ArtToken::Block, ArtToken::Attack, ArtToken::Sprint)),
            BLOCK | ATTACK | SPRINT | DODGE
        );
        assert_eq!(combo_action_mask(ArtCombo::empty()), 0);
    }

    #[test]
    fn queued_fire_waits_for_release_then_flushes_after_delay() {
        let mut state = CombatArtState::new(Frames::standard(18), Frames::standard(18), Frames::standard(60));
        state.queued_art = Some((SAKURA_DANCE, ArtToken::Attack, BLOCK | ATTACK));
        state.queue_flush_left = 2;
        state.queue_flush_skip_tick = true;
        assert!(state.try_flush_queued().is_none()); // skip tick
        assert!(state.try_flush_queued().is_none()); // decrement 2 -> 1
        assert_eq!(
            state.try_flush_queued(),
            Some((SAKURA_DANCE, ArtToken::Attack, BLOCK | ATTACK))
        );
    }

    #[test]
    fn upgraded_arts_fall_back_to_base_versions() {
        assert_eq!(art_fallback(ICHIMONJI_DOUBLE), Some(ICHIMONJI));
        assert_eq!(art_fallback(PRAYING_STRIKES_EXORCISM), Some(PRAYING_STRIKES));
        assert_eq!(art_fallback(HIGH_MONK), Some(SENPO_LEAPING_KICKS));
        assert_eq!(art_fallback(SHADOWFALL), Some(SHADOWRUSH));
        assert_eq!(art_fallback(EMPOWERED_MORTAL_DRAW), Some(MORTAL_DRAW));
        assert_eq!(art_fallback(ICHIMONJI), None);
    }
}

/// All combat-art-specific state that used to be scattered across `Mod`.
pub struct CombatArtState {
    pub pending_equip: Option<PendingEquip>,
    pub confirmed_item: Option<ItemID>,
    pub combo: ComboWindow,
    pub cur_art: Option<UID>,
    pub swapout_countdown: Countdown,
    pub attack_delay: u8,
    pub injected_blocks: u8,
    /// After a fresh art swap, start rl fire once attack_delay ends.
    pub pending_rl_attack: bool,
    /// Strip vanilla B+A until block released after a late `l` outside the rl window.
    pub suppress_late_rl_skill: bool,
    /// Keep injecting ATTACK while this combo's last token stays held.
    pub hold_for_attack: Option<ArtToken>,
    /// Remaining settle frames before injecting BLOCK+ATTACK at art start.
    pub art_input_pause_left: u8,
    /// True after the first BLOCK|ATTACK frame that opens the art.
    pub art_attack_latched: bool,
    /// Native action bits of the combo that fired; stripped until injection ends.
    pub combo_suppress_mask: u64,
    /// Latest combo art waiting until sustained fire ends (size 1, newest wins).
    pub queued_art: Option<(UID, ArtToken, u64)>,
    /// Frames left after last-key release before flushing `queued_art` (from cfg).
    pub queue_flush_left: u16,
    /// Skip one flush tick so delay starts counting from the frame after release.
    pub queue_flush_skip_tick: bool,
    /// When hold key is already up (typical after queue flush), keep firing this many frames.
    pub art_tap_frames: u8,
}

impl CombatArtState {
    pub fn new(pair_window: Frames, stage_window: Frames, tail_window: Frames) -> Self {
        Self {
            combo: ComboWindow::new(pair_window, stage_window, tail_window),
            cur_art: None,
            pending_equip: None,
            confirmed_item: None,
            swapout_countdown: Countdown::zero(),
            attack_delay: 0,
            injected_blocks: 0,
            pending_rl_attack: false,
            suppress_late_rl_skill: false,
            hold_for_attack: None,
            art_input_pause_left: 0,
            art_attack_latched: false,
            combo_suppress_mask: 0,
            queued_art: None,
            queue_flush_left: 0,
            queue_flush_skip_tick: false,
            art_tap_frames: 0,
        }
    }
}

impl CombatArtState {
    /// True while a combo-fired art is still settling or hold-injecting.
    pub fn fire_busy(&self) -> bool {
        self.pending_equip.is_some()
            || self.hold_for_attack.is_some()
            || self.pending_rl_attack
            || self.attack_delay > 0
            || self.art_input_pause_left > 0
            || self.art_tap_frames > 0
    }

    pub fn clear_fire(&mut self) {
        self.pending_equip = None;
        self.confirmed_item = None;
        self.attack_delay = 0;
        self.hold_for_attack = None;
        self.art_input_pause_left = 0;
        self.art_attack_latched = false;
        self.pending_rl_attack = false;
        self.art_tap_frames = 0;
        self.combo_suppress_mask = 0;
    }

    /// End sustained fire; if a queued art is waiting, start the cfg flush delay.
    pub fn end_fire_for_queue(&mut self, queue_delay: Frames) {
        self.clear_fire();
        if self.queued_art.is_some() {
            self.queue_flush_left = queue_delay.as_actual();
            self.queue_flush_skip_tick = true;
            log::debug!(
                "ART_QUEUE_WAIT delay={} uid={:?}",
                self.queue_flush_left,
                self.queued_art.as_ref().map(|(uid, _, _)| *uid),
            );
        }
    }

    pub fn clear_queued(&mut self) {
        self.queued_art = None;
        self.queue_flush_left = 0;
        self.queue_flush_skip_tick = false;
    }

    pub fn try_flush_queued(&mut self) -> Option<(UID, ArtToken, u64)> {
        if self.queued_art.is_none() {
            return None;
        }
        if self.queue_flush_skip_tick {
            self.queue_flush_skip_tick = false;
            if self.queue_flush_left == 0 {
                return self.queued_art.take();
            }
            return None;
        }
        if self.queue_flush_left > 0 {
            self.queue_flush_left -= 1;
            if self.queue_flush_left == 0 {
                return self.queued_art.take();
            }
            return None;
        }
        self.queued_art.take()
    }

    pub fn allow_injection(&mut self, slot: Option<ItemID>) -> bool {
        if self.pending_equip.is_some() || self.attack_delay != 0 || self.art_input_pause_left != 0 {
            return false;
        }
        if self.confirmed_item.is_none() || slot != self.confirmed_item {
            log::info!("ART_CANCEL uid={:?} slot changed before injection", self.cur_art);
            self.clear_fire();
            return false;
        }
        if !self.art_attack_latched {
            self.swapout_countdown = Countdown::new(self.cur_art.swapout_cooldown());
            log::info!("ART_INPUT uid={:?} first injected frame", self.cur_art);
            self.art_attack_latched = true;
        }
        true
    }

    pub fn arm_combo_fire(&mut self, hold: ArtToken, held: bool) {
        self.hold_for_attack = Some(hold);
        self.art_input_pause_left = 0;
        self.art_attack_latched = false;
        // If the last key is already up (common when flushing a queued tap), auto-fire briefly.
        self.art_tap_frames = if held {
            0
        } else {
            ART_INPUT_PAUSE_DURATION.saturating_add(3)
        };
    }
}

pub fn get_equipped_combat_art_item_id() -> Option<ItemID> {
    let items = &unsafe { game::player_data()?.as_ref()? }.equiped_items;
    let item_id = items[COMBAT_ART_SLOT as usize];
    if item_id != 256 { ItemID::new(item_id) } else { None }
}

#[derive(Debug, PartialEq, Eq)]
pub enum EquipResult {
    Wait,
    Ready { swapped: bool },
    Cancel,
}

pub struct PendingEquip {
    passage_release: Option<u8>,
    pub uid: UID,
    pub item: ItemID,
    safe_ticks: u8,
    tap_left: u16,
    attempts: u8,
    readback_left: Option<u8>,
}

impl PendingEquip {
    pub fn new(uid: UID, item: ItemID) -> Self {
        Self {
            passage_release: None,
            uid,
            item,
            safe_ticks: 0,
            tap_left: Frames::standard(60).as_actual(),
            attempts: 0,
            readback_left: None,
        }
    }

    pub fn from_slot(from: Option<UID>, uid: UID, item: ItemID) -> Self {
        let mut request = Self::new(uid, item);
        if passage_to_reversal(from, uid) {
            request.passage_release = Some(3);
            log::info!("ART_NEUTRAL from=5600 to=7000 ticks=3");
        }
        request
    }

    pub fn releasing_passage(&self) -> bool {
        self.passage_release.is_some()
    }

    pub fn tick(&mut self, cooldown_done: bool, released: bool) -> EquipResult {
        let item = self.item;
        if self.uid.get_item_id() != Some(item) {
            return EquipResult::Cancel;
        }
        self.poll(
            cooldown_done,
            released,
            get_equipped_combat_art_item_id,
            game::art_switch_flags,
            |force| game::equip_art(item, force),
        )
    }

    fn poll(
        &mut self,
        cooldown_done: bool,
        released: bool,
        slot: impl Fn() -> Option<ItemID>,
        flags: impl Fn() -> Option<(u32, u32)>,
        mut equip: impl FnMut(bool),
    ) -> EquipResult {
        if released {
            if self.tap_left == 0 {
                return EquipResult::Cancel;
            }
            self.tap_left -= 1;
        }
        if slot() == Some(self.item) {
            return EquipResult::Ready {
                swapped: self.attempts != 0,
            };
        }
        // Give the original input handler complete neutral samples with the
        // old slot still equipped. Returning here precedes even a normal equip.
        if let Some(left) = &mut self.passage_release {
            if *left > 0 {
                *left -= 1;
                return EquipResult::Wait;
            }
        }
        if let Some(left) = &mut self.readback_left {
            *left -= 1;
            return if *left == 0 {
                EquipResult::Cancel
            } else {
                EquipResult::Wait
            };
        }

        // A native equip is legal even if the previous art's timer is still running.
        self.attempts += 1;
        equip(false);
        if slot() == Some(self.item) {
            return EquipResult::Ready { swapped: true };
        }

        // The first combo token can itself start a jump, guard or attack.
        // Busy flags cannot distinguish that input from a previous combat art.
        // Only a recent sensitive art warrants extra waiting, and only briefly.
        let observed = flags();
        if self.releasing_passage() || !cooldown_done {
            self.safe_ticks = if matches!(observed, Some((1, _) | (_, 1))) {
                self.safe_ticks + 1
            } else {
                0
            };
            if self.releasing_passage() && self.safe_ticks < 3 {
                if self.attempts == 1 {
                    log::info!("ART_PASSAGE_WAIT flags={observed:?}");
                }
                if self.attempts >= 30 {
                    log::info!("ART_PASSAGE_TIMEOUT flags={observed:?}");
                    return EquipResult::Cancel;
                }
                return EquipResult::Wait;
            }
            if self.safe_ticks < 3 && self.attempts < 6 {
                return EquipResult::Wait;
            }
        }
        equip(true);
        let matched = slot() == Some(self.item);
        log::info!(
            "ART_FORCE uid={} attempts={} flags={observed:?} matched={matched}",
            self.uid,
            self.attempts
        );
        if matched {
            return EquipResult::Ready { swapped: true };
        }
        // Allow a delayed slot update but never spam force while the key is held.
        self.readback_left = Some(6);
        EquipResult::Wait
    }
}

/// Native action bits owned by a two- or three-token combo. `Sprint` also
/// suppresses the companion dodge/step action so the combo does not get
/// preempted.
pub fn combo_action_mask(combo: ArtCombo) -> u64 {
    [combo.first(), combo.second(), combo.third()]
        .into_iter()
        .flatten()
        .map(|token| match token {
            ArtToken::Block => BLOCK,
            ArtToken::Attack => ATTACK,
            ArtToken::Interact => INTERACT,
            ArtToken::Grapple => GRAPPLE,
            ArtToken::Jump => JUMP,
            ArtToken::Sprint => SPRINT | DODGE,
            ArtToken::Crouch => CROUCH,
            ArtToken::Up
            | ArtToken::Right
            | ArtToken::Down
            | ArtToken::Left
            // Prosthetic tokens never appear in a combat-art combo.
            | ArtToken::ProstheticSwitch
            | ArtToken::ProstheticUse => 0,
        })
        .fold(0, |mask, bit| mask | bit)
}
