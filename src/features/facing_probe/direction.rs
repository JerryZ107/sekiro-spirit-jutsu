//! Optional local diagnostic. Never invoke the VM or change the HKS result.
use super::{CAMERA, game, hook_util, read_f32, read_f32x4};
use crate::action::{DODGE, JUMP, SPRINT};
use anyhow::{Result, ensure};
use std::{
    cell::Cell,
    ffi::c_void,
    sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

static ENABLED: AtomicBool = AtomicBool::new(false);
static FRAME: AtomicU64 = AtomicU64::new(0);
static SAMPLE: AtomicBool = AtomicBool::new(false);
static TRACE_JUMP: AtomicBool = AtomicBool::new(false);
static TRACE_STEP: AtomicBool = AtomicBool::new(false);

pub(super) fn reference(jump: bool, mode: u32, old: [f32; 3], target: [f32; 4], published: [f32; 4], yaw: Option<f32>) {
    let pending = if jump { &TRACE_JUMP } else { &TRACE_STEP };
    if pending.swap(false, Ordering::AcqRel) {
        log::info!("DIRECTION reference frame={} action={} mode={mode} old={old:.3?} target={target:.3?} published={published:.3?} live_yaw={yaw:.3?}",
                   FRAME.load(Ordering::Relaxed), if jump { "jump" } else { "step" });
    }
}
type Getter = unsafe extern "system" fn(usize) -> i32;
static ORIGINAL: OnceLock<Getter> = OnceLock::new();

pub fn install() -> Result<()> {
    ENABLED.store(true, Ordering::Release);
    // 1.06 hkbGetVariable, plus the stack-index and string layout checks.
    let target = 0x1413f9550;
    ensure!(
        crate::hook_target_ready(
            target,
            &[
                0x48, 0x89, 0x5c, 0x24, 8, 0x48, 0x89, 0x6c, 0x24, 0x20, 0x56, 0x57, 0x41, 0x56, 0x48, 0x83, 0xec, 0x20
            ]
        ) && crate::hook_target_ready(0x14147d967, &[0x48, 0x03, 0x51, 0x50, 0x48, 0x3b, 0x51, 0x48])
            && crate::hook_target_ready(0x1414338d1, &[0x49, 0x83, 0xc0, 0x14]),
        "unexpected HKS layout"
    );
    let orig = hook_util::create_hook_with_retry(target as *mut c_void, getter as *mut c_void, "direction HKS", false)?;
    ensure!(
        ORIGINAL
            .set(unsafe { std::mem::transmute::<*mut c_void, Getter>(orig) })
            .is_ok(),
        "duplicate HKS probe"
    );
    log::info!("DIRECTION trace ready");
    Ok(())
}

// The first pair is read by vanilla. The other two pairs are read-only
// diagnostics in the player script, in a different order for jump and step.
#[derive(Clone, Copy, Default)]
struct Sequence {
    vm: usize,
    keys: [u8; 6],
    values: [f32; 6],
}

impl Sequence {
    fn push(&mut self, vm: usize, key: u8, value: f32) -> Option<(&'static str, [f32; 6])> {
        if self.vm != vm || key == 0 || !value.is_finite() {
            self.keys = [0; 6];
            self.vm = vm;
            if key == 0 || !value.is_finite() {
                return None;
            }
        }
        self.keys.rotate_left(1);
        self.values.rotate_left(1);
        self.keys[5] = key;
        self.values[5] = value;
        let [a, b, c, d, e, f] = self.values;
        match self.keys {
            [1, 2, 3, 4, 5, 6] => Some(("step", self.values)),
            [3, 4, 1, 2, 5, 6] => Some(("jump", [c, d, a, b, e, f])),
            _ => None,
        }
    }
}
thread_local! { static SEQ: Cell<Sequence> = Cell::new(Sequence::default()); }

// After a successful one-argument getter the VM owns both live 16-byte
// slots, with the interned argument still rooted below the numeric result.
unsafe fn sample(vm: usize) -> Option<(u8, f32)> {
    unsafe {
        let arg = ((vm + 0x50) as *const usize).read();
        let top = ((vm + 0x48) as *const usize).read();
        if arg == 0
            || top.checked_sub(arg) != Some(32)
            || (arg as *const u32).read() & 15 != 4
            || ((arg + 16) as *const u32).read() & 15 != 3
        {
            return None;
        }
        let text = ((arg + 8) as *const usize).read();
        if text == 0 {
            return None;
        }
        let len = ((text + 8) as *const usize).read() & 0x3fff_ffff_ffff_ffff;
        if !matches!(len, 9 | 13 | 14) {
            return None;
        }
        let name = std::slice::from_raw_parts((text + 20) as *const u8, len);
        let id = match name {
            b"KickAngle" => 1,
            b"KickStickLevel" => 2,
            b"JumpAngle" => 3,
            b"JumpStickLevel" => 4,
            b"MoveAngle" => 5,
            b"MoveSpeedLevel" => 6,
            _ => return None,
        };
        Some((id, read_f32(arg + 24)))
    }
}

unsafe extern "system" fn getter(vm: usize) -> i32 {
    let result = unsafe { ORIGINAL.get().unwrap()(vm) };
    if result == 1 && ENABLED.load(Ordering::Relaxed) {
        let (key, value) = unsafe { sample(vm) }.unwrap_or_default();
        let _ = SEQ.try_with(|slot| {
            let mut seq = slot.get();
            let complete = seq.push(vm,key,value);
            slot.set(seq);
            if let Some((kind,[k,kl,j,jl,m,ml])) = complete {
                SAMPLE.store(true,Ordering::Release);
                log::info!("DIRECTION hks frame={} action={kind} virtual={} KickAngle={k:.2} KickStickLevel={kl:.3} JumpAngle={j:.2} JumpStickLevel={jl:.3} MoveAngle={m:.2} MoveSpeedLevel={ml:.3}", FRAME.load(Ordering::Relaxed), super::pseudo_lock::virtual_active());
            }
        });
    }
    result
}

#[derive(Default)]
pub(crate) struct Trace {
    last: u64,
    start: Option<Instant>,
    next: u128,
}

impl Trace {
    pub fn tick(&mut self, action: u64, stick: Option<(f32, f32)>, keys: [bool; 4], virtual_lock: bool) {
        if !ENABLED.load(Ordering::Relaxed) {
            return;
        }
        let frame = FRAME.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        let active = action & (SPRINT | DODGE | JUMP);
        let press = active & !self.last;
        if virtual_lock && press & JUMP != 0 {
            TRACE_JUMP.store(true, Ordering::Release);
        }
        if virtual_lock && press & (SPRINT | DODGE) != 0 {
            TRACE_STEP.store(true, Ordering::Release);
        }
        let change = active != self.last;
        self.last = active;
        let hks = SAMPLE.swap(false, Ordering::AcqRel);
        let now = Instant::now();
        if press != 0 || (hks && self.start.is_none()) {
            self.start = Some(now);
            self.next = 0;
        }
        let Some(start) = self.start else { return };
        let age = now.duration_since(start);
        if age > Duration::from_millis(900) && !hks {
            self.start = None;
            return;
        }
        let ms = age.as_millis();
        if !change && !hks && ms < self.next {
            return;
        }
        self.next = ms + 40;
        let Some(player) = game::player_ins() else { return };
        let Some(physics) = game::player_physics(player) else {
            return;
        };
        let camera = CAMERA.load(Ordering::Acquire);
        if camera == 0 {
            return;
        }
        let (locked, cam, yaw, [x, y, z, _]) = unsafe {
            (
                player.add(super::pseudo_lock::PLAYER_LOCKED_OFFSET).read(),
                read_f32(camera + game::CAMERA_YAW_OFFSET).to_degrees(),
                read_f32(physics as usize + game::PHYSICS_ROTATION_OFFSET + 4).to_degrees(),
                read_f32x4(physics as usize + 0x80),
            )
        };
        log::info!(
            "DIRECTION input frame={frame} ms={ms} bits={active:#x} press={press:#x} virtual={virtual_lock} locked={locked} WDSA={keys:?} stick={stick:?} cam={cam:.2} yaw={yaw:.2} xyz=({x:.3},{y:.3},{z:.3})"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sample_decodes_only_a_live_numeric_result() {
        let mut vm = [0usize; 12];
        let mut stack = [4usize, 0, 3, (-62.25f32).to_bits() as usize];
        let mut name = [0usize; 5];
        stack[1] = name.as_ptr() as usize;
        vm[10] = stack.as_ptr() as usize;
        vm[9] = vm[10] + 32;
        let state = vm.as_ptr() as usize;
        for (index, key) in [
            "KickAngle",
            "KickStickLevel",
            "JumpAngle",
            "JumpStickLevel",
            "MoveAngle",
            "MoveSpeedLevel",
        ]
        .iter()
        .enumerate()
        {
            name[1] = key.len();
            unsafe {
                std::ptr::copy_nonoverlapping(key.as_ptr(), name.as_mut_ptr().cast::<u8>().add(20), key.len());
                assert_eq!(sample(state), Some((index as u8 + 1, -62.25)));
            }
        }
        stack[2] = 4;
        std::hint::black_box(&stack);
        assert_eq!(unsafe { sample(state) }, None);
    }

    #[test]
    fn groups_only_same_vm_and_preserves_native_order() {
        let mut seq = Sequence::default();
        for key in 1..=5 {
            assert!(seq.push(1, key, key as f32).is_none());
        }
        assert_eq!(seq.push(1, 6, 6.), Some(("step", [1., 2., 3., 4., 5., 6.])));
        for key in [3, 4, 1, 2, 5] {
            seq.push(2, key, key as f32);
        }
        assert_eq!(seq.push(2, 6, 6.), Some(("jump", [1., 2., 3., 4., 5., 6.])));
        for key in 1..=5 {
            seq.push(1, key, 0.);
        }
        assert_eq!(seq.push(2, 6, 0.), None);
    }
}
