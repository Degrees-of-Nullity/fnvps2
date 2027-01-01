//! `pieces::sent` against the engine's own edges of the screen, which are linked in from runtime/core.

use corecheck as _;
use outdoors::pieces::sent;
use room::{Batch, Collision, Room};

#[repr(C)]
struct Camera {
    eye: [f32; 3],
    yaw: f32,
    pitch: f32,
    roll: f32,
    closer: f32,
}
#[repr(C)]
struct Frame {
    axis: [[f32; 3]; 3],
    at: [f32; 3],
}
extern "C" {
    fn law_camera_size() -> u32;
    fn law_camera_closer_offset() -> u32;
    fn law_frame_size() -> u32;
    fn law_misses(c: *const Camera, f: *const Frame, reach: f32) -> bool;
}

#[test]
fn the_same_is_left_out_as_in_the_engine() {
    assert_eq!(unsafe { law_camera_size() } as usize, std::mem::size_of::<Camera>(), "Camera size mismatch");
    assert_eq!(unsafe { law_camera_closer_offset() } as usize, std::mem::offset_of!(Camera, closer), "Camera::closer offset mismatch");
    assert_eq!(unsafe { law_frame_size() } as usize, std::mem::size_of::<Frame>(), "Frame size mismatch");
    let mut random = 7u32;
    let mut next = |most: f32| {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((random >> 8) as f32 / 8_388_608.0 - 1.0) * most
    };
    let (mut seen, mut differ) = (0, 0);
    let solids = Collision::build(&[[[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]]).unwrap();
    let mut room = Room::build([0.0; 3], 0.0, vec![], &[], solids);
    for _ in 0..200_000 {
        let camera = Camera { eye: [next(900.0), next(900.0), next(200.0)], yaw: next(3.2), pitch: next(1.3), roll: 0.0, closer: 0.0 };
        let at = [next(3000.0), next(3000.0), next(1500.0)];
        room.batches = vec![Batch { texture: 0, first: 0, count: 3, min: at, max: at }];
        let shows = sent(&room, camera.eye, [0.0; 3], camera.yaw, camera.pitch).0 > 0;
        let frame = Frame { axis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at };
        seen += u32::from(shows);
        // The engine's near plane is 6 units ahead.
        differ += u32::from(shows == unsafe { law_misses(&camera, &frame, 0.0) });
    }
    assert!(seen > 10_000 && differ < 60, "{differ} differ, {seen} seen");
}
