//! Points in space and the turning camera.

const MODEL_Y_OFFSET: f64 = 1.2;
/// The camera looks slightly down, so the gap between the hemispheres shows.
const CAMERA_PITCH: f64 = 0.20;
const CAMERA_DISTANCE: f64 = 170.0;
const PROJECT_SCALE: f64 = 1.25;
const DEPTH_EXTENT: f64 = 40.0;
pub const CANVAS_CENTER: f64 = 50.0;
#[derive(Clone, Copy)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Clone, Copy)]
pub struct Projected {
    pub x: f64,
    pub y: f64,
    /// Normalised depth in `0..=1`: `1` is closest to the viewer (front-facing).
    pub front: f64,
}

/// Rotation around the vertical axis, camera pitch and perspective.
pub struct Projection {
    sin: f64,
    cos: f64,
    sin_pitch: f64,
    cos_pitch: f64,
}

impl Projection {
    pub fn new(angle: f64) -> Self {
        let (sin, cos) = angle.sin_cos();
        let (sin_pitch, cos_pitch) = CAMERA_PITCH.sin_cos();
        Self {
            sin,
            cos,
            sin_pitch,
            cos_pitch,
        }
    }

    /// How directly a surface direction points at the viewer: `1` is straight on.
    pub fn facing(&self, normal: Vec3) -> f64 {
        let yawed_z = -normal.x * self.sin + normal.z * self.cos;
        normal.y * self.sin_pitch + yawed_z * self.cos_pitch
    }

    pub fn project(&self, point: Vec3) -> Projected {
        let yawed_x = point.x * self.cos + point.z * self.sin;
        let yawed_z = -point.x * self.sin + point.z * self.cos;
        let tilted_y = point.y * self.cos_pitch - yawed_z * self.sin_pitch;
        let tilted_z = point.y * self.sin_pitch + yawed_z * self.cos_pitch;
        let perspective = CAMERA_DISTANCE / (CAMERA_DISTANCE - tilted_z);
        let scale = perspective * PROJECT_SCALE;
        let front = ((tilted_z + DEPTH_EXTENT) / (2.0 * DEPTH_EXTENT)).clamp(0.0, 1.0);
        Projected {
            x: CANVAS_CENTER + yawed_x * scale,
            y: CANVAS_CENTER + (tilted_y + MODEL_Y_OFFSET) * scale,
            front,
        }
    }
}
