//! Where glass is drawn while it moves (lot D-42, ADR 0051). A glass declares the blur region of
//! its surface from its layout (`glass::declare`), but `animated::Reveal` draws its content
//! faded, moved, scaled and cut without changing that layout: a panel that unfolds would leave
//! its blur whole, in place and at full opacity, from its first frame. So each `Reveal` lays its
//! motion here while its content is operated on, and a glass declares itself where, and as
//! opaque as, it is drawn. Operations run on the interface's thread, one at a time: a stack per
//! thread, as `color::with_opacity` does for colors.

use std::cell::RefCell;

use iced::{Rectangle, Vector};

/// A motion from the layout to where it is drawn: scaled by `scale` from the origin, then moved
/// by `offset`; faded to `opacity`; cut to `clip` (where it is drawn), if any.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    pub scale: f32,
    pub offset: Vector,
    pub opacity: f32,
    pub clip: Option<Rectangle>,
}

impl Motion {
    /// No motion: drawn where it is laid out.
    pub const REST: Self = Self {
        scale: 1.0,
        offset: Vector::ZERO,
        opacity: 1.0,
        clip: None,
    };

    /// `rect` where it is drawn.
    pub fn apply(&self, rect: Rectangle) -> Rectangle {
        Rectangle {
            x: rect.x * self.scale + self.offset.x,
            y: rect.y * self.scale + self.offset.y,
            width: rect.width * self.scale,
            height: rect.height * self.scale,
        }
    }

    /// `inner`, given in the layout of this motion's content, then this motion: what a `Reveal`
    /// inside another one does.
    pub fn then(&self, inner: &Motion) -> Motion {
        let clip = inner.clip.map(|c| self.apply(c));
        let clip = match (clip, self.clip) {
            (Some(a), Some(b)) => Some(a.intersection(&b).unwrap_or(Rectangle {
                width: 0.0,
                height: 0.0,
                ..a
            })),
            (a, b) => a.or(b),
        };
        Motion {
            scale: self.scale * inner.scale,
            offset: Vector::new(
                self.scale * inner.offset.x + self.offset.x,
                self.scale * inner.offset.y + self.offset.y,
            ),
            opacity: self.opacity * inner.opacity,
            clip,
        }
    }
}

thread_local! {
    static STACK: RefCell<Vec<Motion>> = const { RefCell::new(Vec::new()) };
}

/// The motion of everything operated on now: those of the `Reveal`s around it, composed.
pub fn current() -> Motion {
    STACK.with(|s| s.borrow().last().copied().unwrap_or(Motion::REST))
}

/// Runs `f` with `motion` laid over the current one: `f` operates on the content it moves.
pub fn with<R>(motion: Motion, f: impl FnOnce() -> R) -> R {
    /// Takes the motion off again, even if `f` panics.
    struct Pop;
    impl Drop for Pop {
        fn drop(&mut self) {
            STACK.with(|s| s.borrow_mut().pop());
        }
    }
    let composed = current().then(&motion);
    STACK.with(|s| s.borrow_mut().push(composed));
    let _pop = Pop;
    f()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Rectangle {
        Rectangle::new((x, y).into(), (w, h).into())
    }

    #[test]
    fn nested_motions_compose_from_the_inside_out() {
        let outer = Motion {
            scale: 0.5,
            offset: Vector::new(10.0, 0.0),
            opacity: 0.5,
            clip: Some(rect(0.0, 0.0, 100.0, 100.0)),
        };
        let inner = Motion {
            scale: 1.0,
            offset: Vector::new(20.0, 4.0),
            opacity: 0.5,
            clip: Some(rect(0.0, 0.0, 300.0, 40.0)),
        };
        let (got, want) = with(outer, || {
            with(inner, || {
                let r = rect(0.0, 0.0, 40.0, 20.0);
                (current(), outer.apply(inner.apply(r)))
            })
        });
        assert_eq!(got.apply(rect(0.0, 0.0, 40.0, 20.0)), want);
        assert_eq!(got.opacity, 0.25);
        // The inner cut, moved by the outer motion, then cut by the outer one.
        assert_eq!(got.clip, Some(rect(10.0, 0.0, 90.0, 20.0)));
        // Left: at rest again.
        assert_eq!(current(), Motion::REST);
    }
}
