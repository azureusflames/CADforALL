//! Image underlays shown in the viewport (ADR-031): the edited sketch's
//! pictures on top of the model, other sketches' pictures only when they ask
//! to be shown outside sketch editing (and the sketch is visible).

use super::ModelBackend;
use crate::commands::DocKind;
use crate::scene::underlay::{quad, UnderlayQuad};

impl ModelBackend {
    pub(crate) fn underlay_quads(&self) -> Vec<UnderlayQuad> {
        if self.active_kind() != DocKind::PartStudio {
            return vec![];
        }
        let mut out = Vec::new();
        let editing = self.sketch.as_ref().map(|s| s.feature());
        if let Some(s) = &self.sketch {
            let ed = &s.editor;
            out.extend(ed.sketch().underlays.iter().filter_map(|u| quad(u, ed.plane(), true)));
        }
        let state = match &self.sketch {
            Some(s) => Some(&s.live.base),
            None => self.session.result(self.studio),
        };
        if let Some(st) = state {
            for (fid, sk) in &st.sketches {
                if Some(*fid) == editing || self.hidden.contains(&fid.0) {
                    continue;
                }
                out.extend(sk.sketch.underlays.iter().filter(|u| u.show_outside_edit).filter_map(|u| quad(u, &sk.plane, false)));
            }
        }
        out
    }
}
