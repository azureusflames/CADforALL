//! Named standard views (Z up, front looks along +Y).

use cad_core::{DMat3, DQuat, DVec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandardView {
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
    Iso,
}

impl StandardView {
    pub const ALL: [StandardView; 7] =
        [Self::Front, Self::Back, Self::Left, Self::Right, Self::Top, Self::Bottom, Self::Iso];

    /// Direction from the target towards the eye, and the screen-up vector.
    pub fn eye_dir_up(self) -> (DVec3, DVec3) {
        match self {
            Self::Front => (DVec3::NEG_Y, DVec3::Z),
            Self::Back => (DVec3::Y, DVec3::Z),
            Self::Left => (DVec3::NEG_X, DVec3::Z),
            Self::Right => (DVec3::X, DVec3::Z),
            Self::Top => (DVec3::Z, DVec3::Y),
            Self::Bottom => (DVec3::NEG_Z, DVec3::NEG_Y),
            Self::Iso => (DVec3::new(1.0, -1.0, 1.0).normalize(), DVec3::Z),
        }
    }

    pub fn rotation(self) -> DQuat {
        let (d, up) = self.eye_dir_up();
        rotation_from_eye_dir(d, up)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Front => "Front",
            Self::Back => "Back",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Top => "Top",
            Self::Bottom => "Bottom",
            Self::Iso => "Isometric",
        }
    }
}

/// Camera rotation whose local +Z points along `eye_dir` with `up` projected as +Y.
pub fn rotation_from_eye_dir(eye_dir: DVec3, up: DVec3) -> DQuat {
    let z = eye_dir.normalize();
    let mut x = up.cross(z);
    if x.length_squared() < 1e-12 {
        x = cad_core::any_perpendicular(z);
    }
    let x = x.normalize();
    let y = z.cross(x);
    DQuat::from_mat3(&DMat3::from_cols(x, y, z)).normalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_view_axes() {
        let r = StandardView::Front.rotation();
        assert!((r * DVec3::NEG_Z - DVec3::Y).length() < 1e-9); // looking along +Y
        assert!((r * DVec3::Y - DVec3::Z).length() < 1e-9);
        assert!((r * DVec3::X - DVec3::X).length() < 1e-9);
    }

    #[test]
    fn top_view_axes() {
        let r = StandardView::Top.rotation();
        assert!((r * DVec3::NEG_Z - DVec3::NEG_Z).length() < 1e-9);
        assert!((r * DVec3::X - DVec3::X).length() < 1e-9);
    }
}
