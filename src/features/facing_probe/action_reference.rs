//! Sekiro 1.06. The native angle calculator takes a separate reference
//! object as argument 5. Keep its camera data and replace only the lock
//! point for this call. No writes to the shared object or HKS outputs.
use super::{direction, hook_util, pseudo_lock};
use anyhow::{Result, ensure};
use std::{
    ffi::c_void,
    mem::MaybeUninit,
    sync::{Mutex, OnceLock},
};

const CALCULATE: usize = 0x140b4bbb0;
type Calculate =
    unsafe extern "system" fn(usize, usize, usize, usize, *const Reference, u32, u32, u32, u32, u32) -> usize;
static ORIGINAL: OnceLock<Calculate> = OnceLock::new();
static CURRENT: Mutex<Option<(usize, [f32; 4])>> = Mutex::new(None);

// The locked path reads rotation, camera position and target at +90, +A0,
// +B0. Preserve padding as uninitialized bytes. MOVAPS needs 16-byte alignment.
#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct Reference {
    prefix: [MaybeUninit<u8>; 0xb0],
    point: [f32; 3],
    tail: MaybeUninit<u32>,
}

pub(super) fn install() -> Result<()> {
    for (address, bytes) in [
        (
            CALCULATE,
            &[
                0x48, 0x8b, 0xc4, 0x55, 0x53, 0x56, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, 0x48, 0x8d, 0x6c,
                0x24, 0xb0,
            ][..],
        ),
        (0x140b4b002, &[0x4c, 0x8b, 0xb1, 0x80, 0, 0, 0]),
        (
            0x140b4b46c,
            &[
                0xc7, 0x44, 0x24, 0x28, 0x1d, 0, 0, 0, 0x48, 0x89, 0x74, 0x24, 0x20, 0xe8, 0x32, 7, 0, 0,
            ],
        ),
        (
            0x140b4b54a,
            &[
                0xc7, 0x44, 0x24, 0x28, 0x23, 0, 0, 0, 0x48, 0x89, 0x74, 0x24, 0x20, 0xe8, 0x54, 6, 0, 0,
            ],
        ),
        (0x140b4bef3, &[0xf3, 0x0f, 0x10, 0x9f, 0xb8, 0, 0, 0]),
        (0x140b4bf15, &[0xf3, 0x0f, 0x10, 0xa7, 0xb0, 0, 0, 0]),
    ] {
        ensure!(
            crate::hook_target_ready(address, bytes),
            "动作参考坐标入口不匹配 {address:#x}"
        );
    }
    let ptr = hook_util::create_hook_with_retry(
        CALCULATE as *mut c_void,
        detour as *mut c_void,
        "jump/step reference",
        false,
    )?;
    ensure!(
        ORIGINAL
            .set(unsafe { std::mem::transmute::<*mut c_void, Calculate>(ptr) })
            .is_ok(),
        "重复安装动作方向钩子"
    );
    Ok(())
}

pub(super) fn clear() {
    if let Ok(mut slot) = CURRENT.lock() {
        *slot = None;
    }
}

pub(super) fn publish(input: usize, point: [f32; 4]) {
    if let Ok(mut slot) = CURRENT.lock() {
        *slot = (input != 0 && point.iter().all(|x| x.is_finite())).then_some((input, point));
    }
}

fn selected(input: usize, ids: (u32, u32, u32), active: bool) -> Option<[f32; 4]> {
    if !active || !matches!(ids, (29, 30, 4) | (35, 36, 5)) {
        return None;
    }
    let (owner, point) = (*CURRENT.lock().ok()?)?;
    (owner == input).then_some(point)
}

unsafe extern "system" fn detour(
    ctx: usize,
    vector: usize,
    level: usize,
    input: usize,
    source: *const Reference,
    angle_id: u32,
    level_id: u32,
    button: u32,
    update: u32,
    mode: u32,
) -> usize {
    let original = *ORIGINAL.get().expect("installed before enabling");
    let active = pseudo_lock::virtual_active() && !super::realign_disabled() && !source.is_null();
    let ids = (angle_id, level_id, button);
    let target = selected(input, ids, active).and_then(|published| {
        let (point, yaw) = pseudo_lock::action_point(input, published)?;
        // No lock is held across engine calls. Discard the sample if the
        // manager has already withdrawn or replaced the published target.
        if selected(input, ids, pseudo_lock::virtual_active())? != published {
            return None;
        }
        let old = unsafe { std::ptr::addr_of!((*source).point).read_unaligned() };
        direction::reference(angle_id == 29, mode, old, point, published, yaw);
        Some(point)
    });
    unsafe {
        forward(
            original, ctx, vector, level, input, source, angle_id, level_id, button, update, mode, target,
        )
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn forward(
    original: Calculate,
    ctx: usize,
    vector: usize,
    level: usize,
    input: usize,
    source: *const Reference,
    angle_id: u32,
    level_id: u32,
    button: u32,
    update: u32,
    mode: u32,
    target: Option<[f32; 4]>,
) -> usize {
    let mut local;
    let reference = if let Some(point) = target {
        local = unsafe { source.read_unaligned() };
        local.point.copy_from_slice(&point[..3]);
        &local as *const Reference
    } else {
        source
    };
    unsafe {
        original(
            ctx, vector, level, input, reference, angle_id, level_id, button, update, mode,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_and_withdraws_on_lock_transitions() {
        let point = [1., 2., 3., 1.];
        publish(27, point);
        for ids in [(29, 30, 4), (35, 36, 5)] {
            assert_eq!(selected(27, ids, true), Some(point));
            assert_eq!(selected(28, ids, true), None);
            assert_eq!(selected(27, ids, false), None);
        }
        for ids in [(31, 32, 0), (33, 34, 1), (35, 36, 4), (29, 31, 4)] {
            assert_eq!(selected(27, ids, true), None);
        }
        clear();
        assert_eq!(selected(27, (29, 30, 4), true), None);
        publish(27, [f32::NAN; 4]);
        assert_eq!(selected(27, (35, 36, 5), true), None);
    }

    #[test]
    fn forwards_all_parameters_with_only_local_target_changed() {
        unsafe extern "system" fn mock(
            ctx: usize,
            v: usize,
            l: usize,
            i: usize,
            r: *const Reference,
            a: u32,
            b: u32,
            c: u32,
            d: u32,
            e: u32,
        ) -> usize {
            let p = unsafe { &*r };
            let camera = unsafe { p.prefix[0x94].assume_init() };
            if (v, l, i, a, b, c, d, e, camera) != (2, 3, 4, 29, 30, 4, 1, 0, 71) || r as usize % 16 != 0 {
                return 0;
            }
            if ctx == r as usize && p.point == [0.; 3] {
                1
            } else if ctx != r as usize && p.point == [5., 6., 7.] {
                2
            } else {
                0
            }
        }
        assert_eq!(std::mem::offset_of!(Reference, point), 0xb0);
        assert_eq!(std::mem::size_of::<Reference>(), 0xc0);
        let data = Reference {
            prefix: [MaybeUninit::new(71); 0xb0],
            point: [0.; 3],
            tail: MaybeUninit::uninit(),
        };
        for (target, expected) in [(None, 1), (Some([5., 6., 7., 1.]), 2)] {
            let ret = unsafe {
                forward(
                    mock,
                    &data as *const _ as usize,
                    2,
                    3,
                    4,
                    &data,
                    29,
                    30,
                    4,
                    1,
                    0,
                    target,
                )
            };
            assert_eq!(ret, expected);
            assert_eq!(data.point, [0.; 3]);
        }
    }
}
