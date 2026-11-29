//! Bringing the cell the keyboard selected into view (lot UI-15), as Control Room brings a
//! setting (audit C11): an operation finds the scroll area and the selected cell in the laid
//! out view, and gives where the area should be scrolled for the cell to show whole.

use iced::advanced::widget::operation::{Outcome, Scrollable};
use iced::advanced::widget::{self, Id, Operation};
use iced::{Rectangle, Task, Vector};
use sherlock_ui::apps as look;

/// The offset the area `area` should take for the cell `cell` to show: `None` when either is
/// not there, or the cell shows whole already.
pub fn find(area: &'static str, cell: &'static str) -> Task<Option<f32>> {
    widget::operate(Find {
        area: Id::new(area),
        cell: Id::new(cell),
        scrollable: None,
        found: None,
    })
}

struct Find {
    area: Id,
    cell: Id,
    /// The area: its visible bounds, its content's, and how far it is scrolled.
    scrollable: Option<(Rectangle, Rectangle, Vector)>,
    found: Option<Rectangle>,
}

impl Operation<Option<f32>> for Find {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Option<f32>>)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&self.cell) {
            self.found = Some(bounds);
        }
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        if id == Some(&self.area) {
            self.scrollable = Some((bounds, content_bounds, translation));
        }
    }

    fn finish(&self) -> Outcome<Option<f32>> {
        Outcome::Some(target(self.scrollable, self.found))
    }
}

/// Where the area goes for the cell to show, `REVEAL_MARGIN` clear of the edge it comes from;
/// nothing when it shows whole.
fn target(
    scrollable: Option<(Rectangle, Rectangle, Vector)>,
    cell: Option<Rectangle>,
) -> Option<f32> {
    let ((bounds, content, translation), cell) = (scrollable?, cell?);
    let now = translation.y;
    let top = cell.y - content.y;
    let bottom = top + cell.height;
    let most = (content.height - bounds.height).max(0.0);
    let to = if top < now {
        top - look::REVEAL_MARGIN
    } else if bottom > now + bounds.height {
        bottom + look::REVEAL_MARGIN - bounds.height
    } else {
        return None;
    };
    Some(to.clamp(0.0, most))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(y: f32, height: f32) -> Rectangle {
        Rectangle {
            x: 0.0,
            y,
            width: 100.0,
            height,
        }
    }

    #[test]
    fn a_cell_out_of_view_is_scrolled_to() {
        let area = (
            rect(100.0, 300.0),
            rect(100.0, 1000.0),
            Vector::new(0.0, 0.0),
        );
        // Below: its bottom comes to the bottom of the area.
        let to = target(Some(area), Some(rect(500.0, 100.0))).unwrap();
        assert_eq!(to, 500.0 + 100.0 + look::REVEAL_MARGIN - 100.0 - 300.0);
        // Shown whole: nothing moves.
        assert_eq!(target(Some(area), Some(rect(150.0, 100.0))), None);
        // Above, once scrolled: its top comes to the top.
        let scrolled = (area.0, area.1, Vector::new(0.0, 400.0));
        let to = target(Some(scrolled), Some(rect(200.0, 100.0))).unwrap();
        assert_eq!(to, 100.0 - look::REVEAL_MARGIN);
        // Never past the ends.
        assert_eq!(target(Some(scrolled), Some(rect(100.0, 50.0))), Some(0.0));
        assert_eq!(target(None, Some(rect(0.0, 1.0))), None);
    }
}
