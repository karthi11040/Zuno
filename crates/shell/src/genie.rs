//! Adapter between Zuno's shell and the hardware-only `genie-gpu` crate.
pub use genie_gpu::{allow_once, play, snapshot_if_visible, suppress, warm_up, PxRect};

fn activate(h: isize) {
    zuno_platform::wins::activate(h);
}

pub fn play_restore(h: isize, src_icon: PxRect, scale: f32, activate_after: bool) -> bool {
    genie_gpu::play_restore_with(h, src_icon, scale, activate_after.then_some(activate))
}
