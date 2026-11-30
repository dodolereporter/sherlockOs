//! What Sherlock does: a mood, played by the rules of the model's repository.
//!
//! - A body action plays at all times: `repos` from the start, so no accessory shows by
//!   mistake. Two actions cross-fade over 0.25 s.
//! - A reaction (`salut`, `desole`, `reussite`) plays once, then `repos` comes back. A state
//!   with an entry (`dort`, `reflechit`) plays its entry, then loops; leaving it plays its exit.
//! - The face layers play over the action, never alone: `yeux_fermes` is held on its last frame
//!   while the eyes stay closed, then fades back; `cligne` comes now and then while they are
//!   open. Each eye plays it at its own time: one eye closes alone, the other stops half way
//!   (`Mood::Peek`). An eye shut by the clip is hidden: the clip shrinks it to 2 % of its size,
//!   which still shows as a dot next to the arc of the closed eye.
//! - The eyes (`eye_L`, `eye_R`, which no clip drives) turn toward a point given by code, both
//!   by the same small rotation in the space of the head: they stay parallel, in their place on
//!   the face, and follow the head wherever it turns or leans.
//!   The head follows them part of the way (lot D-24d): with his eyes closed, Sherlock still
//!   bends his head toward the password field.

use std::sync::Arc;

use glam::{Mat4, Quat, Vec3};

use crate::clip::Pose;
use crate::model::Model;

/// Length of a cross-fade between two body actions, and of the eyes reopening.
pub const FADE: f32 = 0.25;
/// How open the ajar eye of `Mood::Peek` is: the height of its eyelid, 1 being wide open. The
/// clip flattens the eye before it shrinks it, so a height of 0.65 is a real half-open eye.
pub const PEEK_OPENING: f32 = 0.65;
/// An eyelid smaller than this in every direction is hidden (scale 0).
pub const HIDDEN_EYELID: f32 = 0.1;
/// Head roll of `Mood::Peek`, in radians (about 8 degrees).
pub const PEEK_TILT: f32 = 0.14;
/// How far the eyes turn to the side, in radians (about 4 degrees). Each eye is a disc on the
/// face, carried by a bone that pivots at the center of the head 0.85 away: turning it slides
/// the disc on the face by 0.85 times the angle. Further, the inner eye reaches the corner of
/// the mouth.
pub const GAZE_LIMIT: f32 = 0.07;
/// How far the eyes turn up, in radians (about 4 degrees).
pub const GAZE_UP: f32 = 0.07;
/// How far the eyes turn down, in radians (about 3 degrees): the mouth is just below them, and
/// the password field the lock screen looks at is far below.
pub const GAZE_DOWN: f32 = 0.05;
/// How far the head turns toward what the eyes look at, in radians: 25 degrees to the side
/// (yaw), 15 degrees up or down (pitch), so that he follows the pointer across the screen
/// (lot M-01) and bends toward the password field below.
pub const HEAD_YAW_LIMIT: f32 = 0.436;
pub const HEAD_PITCH_LIMIT: f32 = 0.262;
/// The head's spring toward its target, critically damped (no overshoot, no jerk): its angular
/// frequency, per second. The eyes are quicker: `SMOOTHING`.
pub const HEAD_SPRING: f32 = 6.0;
/// Shortest and longest wait between two blinks, in seconds.
const BLINK_WAIT: (f32, f32) = (2.5, 6.0);
/// Rate of the exponential smoothing of the gaze and of the head roll, per second: the eyes get
/// there well before the head and its spring (`HEAD_SPRING`).
const SMOOTHING: f32 = 10.0;

/// What Sherlock shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mood {
    /// At rest, blinking now and then.
    #[default]
    Idle,
    /// Waves hello, then rests.
    Wave,
    /// Closes both eyes and keeps them closed.
    EyesClosed,
    /// One eye closed, the other ajar, the head slightly tilted: curious and a bit worried.
    Peek,
    /// Sorry, then rests.
    Sorry,
    /// Happy, then rests.
    Success,
    /// Falls asleep and sleeps.
    Sleep,
    /// Thinks.
    Think,
}

impl From<sherlock_state::State> for Mood {
    /// What every presence shows of Sherlock's state (lot A-24): the panel's mascot and the
    /// companion alike.
    fn from(state: sherlock_state::State) -> Self {
        use sherlock_state::State;
        match state {
            State::Rest | State::Listening => Self::Idle,
            State::Thinking => Self::Think,
            State::WaitingConsent | State::Alert => Self::Peek,
            State::Success => Self::Success,
            State::Failure => Self::Sorry,
        }
    }
}

impl Mood {
    /// The body actions of the mood, in order: every one but the last plays once.
    fn plan(self) -> &'static [&'static str] {
        match self {
            Self::Idle | Self::EyesClosed | Self::Peek => &["repos"],
            Self::Wave => &["salut", "repos"],
            Self::Sorry => &["desole", "repos"],
            Self::Success => &["reussite", "repos"],
            Self::Sleep => &["dort_entree", "dort"],
            Self::Think => &["reflechit_entree", "reflechit"],
        }
    }

    /// The clip that brings the body back to the neutral pose when the mood ends.
    fn exit(self) -> Option<&'static str> {
        match self {
            Self::Sleep => Some("dort_sortie"),
            Self::Think => Some("reflechit_sortie"),
            _ => None,
        }
    }

    /// What each eye does, left then right.
    fn eyes(self) -> [Eye; 2] {
        match self {
            Self::EyesClosed => [Eye::Closed; 2],
            Self::Peek => [Eye::Ajar, Eye::Closed],
            _ => [Eye::Open; 2],
        }
    }
}

/// What one eye does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Eye {
    Open,
    /// Held at `PEEK_OPENING`.
    Ajar,
    Closed,
}

/// One eye in `yeux_fermes`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Eyelid {
    /// Time in the clip: it moves toward the time of the eye's target, then holds.
    time: f32,
    /// Weight of the clip on the eye: 1 while it closes or holds, down to 0 as it reopens.
    weight: f32,
}

/// A body action under way.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Action {
    clip: usize,
    time: f32,
    looping: bool,
}

/// Bones the face uses, found once.
#[derive(Debug, Clone, Copy)]
struct Face {
    eyelids: [usize; 2],
    arcs: [usize; 2],
    eyes: [usize; 2],
    head: usize,
    closing: usize,
    blink: usize,
    /// Time of `yeux_fermes` where the eye is `PEEK_OPENING` high.
    ajar_time: f32,
}

/// Plays a mood on the model, frame after frame.
#[derive(Debug, Clone)]
pub struct Animator {
    model: Arc<Model>,
    face: Option<Face>,
    mood: Mood,
    action: Option<Action>,
    /// Actions still to come; the last one loops.
    queue: Vec<usize>,
    /// The pose being faded from, and how long ago the fade started.
    fading: Option<(Pose, f32)>,
    /// Each eye in `yeux_fermes`, left then right.
    eyelids: [Eyelid; 2],
    /// Time in `cligne`, or `None` between blinks.
    blink_time: Option<f32>,
    until_blink: f32,
    seed: u32,
    tilt: f32,
    gaze_target: Option<Vec3>,
    /// Rotation of both eyes toward the target, in the space of the head.
    gaze: Quat,
    /// Rotation of the head toward the target, in its own space (lot D-24d).
    head_gaze: Quat,
    /// The head's turn toward the gaze, yaw and pitch in the model's space, and their speed.
    head_angles: glam::Vec2,
    head_speed: glam::Vec2,
    /// Whether the head follows the gaze; without (« Réduire les animations »), the eyes only.
    head_follows: bool,
}

impl Animator {
    /// Starts at rest: `repos` at once, as the model's notes ask.
    pub fn new(model: Arc<Model>) -> Self {
        let face = (|| {
            let node = |name| model.node(name);
            let clip = |name| model.clips.iter().position(|c| c.name == name);
            let eyelid = node("eyelid_L")?;
            let closing = clip("yeux_fermes")?;
            Some(Face {
                eyelids: [eyelid, node("eyelid_R")?],
                arcs: [node("eye_happy_L")?, node("eye_happy_R")?],
                eyes: [node("eye_L")?, node("eye_R")?],
                head: node("head")?,
                closing,
                blink: clip("cligne")?,
                ajar_time: time_at_height(&model.clips[closing], eyelid, PEEK_OPENING),
            })
        })();
        let mut animator = Self {
            model,
            face,
            mood: Mood::Idle,
            action: None,
            queue: Vec::new(),
            fading: None,
            eyelids: [Eyelid::default(); 2],
            blink_time: None,
            until_blink: BLINK_WAIT.0,
            seed: 0x5EED,
            tilt: 0.0,
            gaze_target: None,
            gaze: Quat::IDENTITY,
            head_gaze: Quat::IDENTITY,
            head_angles: glam::Vec2::ZERO,
            head_speed: glam::Vec2::ZERO,
            head_follows: true,
        };
        animator.queue = animator.clips(Mood::Idle.plan());
        animator.next_action();
        animator.fading = None;
        animator
    }

    pub fn model(&self) -> &Arc<Model> {
        &self.model
    }

    pub fn mood(&self) -> Mood {
        self.mood
    }

    /// Changes the mood. The same mood again changes nothing; a reaction asked again while it
    /// plays does not restart.
    pub fn set_mood(&mut self, mood: Mood) {
        if mood == self.mood {
            return;
        }
        let mut plan = Vec::new();
        if let Some(exit) = self.mood.exit() {
            plan.extend(self.clips(&[exit]));
        }
        plan.extend(self.clips(mood.plan()));
        self.mood = mood;
        // A loop that is already playing goes on (Idle, EyesClosed and Peek share `repos`).
        if let Some(action) = self.action
            && action.looping
            && plan.first() == Some(&action.clip)
        {
            plan.remove(0);
            if plan.is_empty() {
                return;
            }
        }
        self.queue = plan;
        self.next_action();
    }

    /// Turns the eyes toward `target`, in the space of the model, or back ahead with `None`.
    pub fn look_at(&mut self, target: Option<Vec3>) {
        self.gaze_target = target;
    }

    /// Whether the head turns toward the gaze; `false` (« Réduire les animations »): the eyes
    /// only.
    pub fn set_head_follows(&mut self, follows: bool) {
        self.head_follows = follows;
    }

    /// Moves time on by `dt` seconds.
    pub fn advance(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.25);
        if let Some((_, elapsed)) = &mut self.fading {
            *elapsed += dt;
            if *elapsed >= FADE {
                self.fading = None;
            }
        }
        if let Some(action) = &mut self.action {
            action.time += dt;
            let duration = self.model.clips[action.clip].duration;
            if !action.looping && action.time >= duration && !self.queue.is_empty() {
                self.next_action();
            }
        }

        // Eyes: play the clip to the eye's target and hold it; reopen by a fade.
        if let Some(face) = self.face {
            let end = self.model.clips[face.closing].duration;
            let step = dt / FADE;
            for (eyelid, eye) in self.eyelids.iter_mut().zip(self.mood.eyes()) {
                let target = match eye {
                    Eye::Open => None,
                    Eye::Ajar => Some(face.ajar_time),
                    Eye::Closed => Some(end),
                };
                match target {
                    Some(target) => {
                        if eyelid.weight <= 0.0 {
                            // An open eye starts the clip from its first frame, the open eye.
                            *eyelid = Eyelid {
                                time: 0.0,
                                weight: 1.0,
                            };
                        } else {
                            eyelid.weight = (eyelid.weight + step).min(1.0);
                        }
                        // Toward the target, backward too (from closed to ajar).
                        eyelid.time += (target - eyelid.time).clamp(-dt, dt);
                    }
                    None => {
                        eyelid.weight = (eyelid.weight - step).max(0.0);
                        if eyelid.weight <= 0.0 {
                            eyelid.time = 0.0;
                        }
                    }
                }
            }
        }

        // Blinks, while both eyes are open.
        match &mut self.blink_time {
            Some(time) => {
                *time += dt;
                let length = self
                    .face
                    .map_or(0.0, |f| self.model.clips[f.blink].duration);
                if *time >= length {
                    self.blink_time = None;
                    self.until_blink = self.random_wait();
                }
            }
            None => {
                self.until_blink -= dt;
                if self.until_blink <= 0.0 {
                    if self.eyelids.iter().all(|e| e.weight <= 0.0) {
                        self.blink_time = Some(0.0);
                    } else {
                        self.until_blink = self.random_wait();
                    }
                }
            }
        }

        let smoothing = 1.0 - (-SMOOTHING * dt).exp();
        let tilt = if self.mood == Mood::Peek {
            PEEK_TILT
        } else {
            0.0
        };
        self.tilt += (tilt - self.tilt) * smoothing;
        self.gaze = self.gaze.slerp(self.gaze_wanted(), smoothing).normalize();
        // The head on its spring, toward the turn wanted (semi-implicit, stable at this rate).
        let wanted = self.head_wanted();
        let pull = (wanted - self.head_angles) * HEAD_SPRING * HEAD_SPRING
            - self.head_speed * 2.0 * HEAD_SPRING;
        self.head_speed += pull * dt;
        self.head_angles += self.head_speed * dt;
        self.head_gaze = self.head_turn();
    }

    /// The pose of this frame.
    pub fn pose(&self) -> Pose {
        let mut pose = self.body();
        let Some(face) = self.face else {
            return pose;
        };
        let closing = &self.model.clips[face.closing];
        for (side, eyelid) in self.eyelids.iter().enumerate() {
            let (lid, arc) = (face.eyelids[side], face.arcs[side]);
            let mask = |node| if node == lid || node == arc { 1.0 } else { 0.0 };
            closing.apply(&mut pose, eyelid.time, eyelid.weight, mask);
        }
        if let Some(time) = self.blink_time {
            let open = 1.0 - self.eyelids[0].weight.max(self.eyelids[1].weight);
            self.model.clips[face.blink].apply(&mut pose, time, open, |_| 1.0);
        }
        for lid in face.eyelids {
            let scale = &mut pose.transforms[lid].scale;
            if scale.max_element() < HIDDEN_EYELID {
                *scale = Vec3::ZERO;
            }
        }
        self.turn_head(&mut pose, face);
        // A shut eye no longer looks anywhere: its arc stays where the eye rests. Turned toward
        // the field below, it would slide down onto the mouth.
        let end = closing.duration;
        let span = (end - face.ajar_time).max(1e-3);
        for (eye, eyelid) in face.eyes.iter().zip(self.eyelids) {
            let shut = eyelid.weight * ((eyelid.time - face.ajar_time) / span).clamp(0.0, 1.0);
            let eye = &mut pose.transforms[*eye];
            let gaze = Quat::IDENTITY.slerp(self.gaze, 1.0 - shut);
            // The eyes are children of the head: the gaze, in the space of the head, comes
            // before the eye's own rotation, the same for both.
            eye.rotation = (gaze * eye.rotation).normalize();
        }
        pose
    }

    /// The skinning matrices of this frame.
    pub fn joints(&self) -> Vec<Mat4> {
        self.pose().joint_matrices(&self.model)
    }

    /// How open each eye is in this frame, left then right: the height of its eyelid, 1 wide
    /// open, 0 hidden.
    pub fn openness(&self) -> [f32; 2] {
        let pose = self.pose();
        self.face.map_or([1.0; 2], |face| {
            face.eyelids.map(|lid| pose.transforms[lid].scale.z)
        })
    }

    /// The name of the body action playing.
    pub fn action(&self) -> Option<&str> {
        self.action.map(|a| self.model.clips[a.clip].name.as_str())
    }

    /// The body action alone, cross-faded from the previous one.
    fn body(&self) -> Pose {
        let model = &self.model;
        let current = match self.action {
            Some(action) => {
                let clip = &model.clips[action.clip];
                let time = if action.looping && clip.duration > 0.0 {
                    action.time % clip.duration
                } else {
                    action.time.min(clip.duration)
                };
                Pose::sampled(model, clip, time)
            }
            None => Pose::rest(model),
        };
        match &self.fading {
            Some((from, elapsed)) => from.blend(&current, smooth(*elapsed / FADE)),
            None => current,
        }
    }

    /// Starts the next action of the queue, fading from the pose shown now.
    fn next_action(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        let from = self.body();
        let clip = self.queue.remove(0);
        self.action = Some(Action {
            clip,
            time: 0.0,
            looping: self.queue.is_empty(),
        });
        self.fading = Some((from, 0.0));
    }

    fn clips(&self, names: &[&str]) -> Vec<usize> {
        names
            .iter()
            .filter_map(|name| self.model.clips.iter().position(|c| c.name == *name))
            .collect()
    }

    /// What the code adds to the head of the body action: the turn toward the gaze (lot D-24d)
    /// and the roll of `Mood::Peek`.
    fn turn_head(&self, pose: &mut Pose, face: Face) {
        let head = &mut pose.transforms[face.head];
        head.rotation =
            (head.rotation * self.head_gaze * Quat::from_rotation_z(self.tilt)).normalize();
    }

    /// The rotation that turns both eyes toward the target, in the space of the head, where the
    /// face looks along +Z: a turn to the side within `GAZE_LIMIT`, up within `GAZE_UP`, down
    /// within `GAZE_DOWN` (an ellipse between them).
    ///
    /// The bones of the eyes point at the eyes along their Y axis, 27 degrees off the face's
    /// direction, from the center of the head. Aiming that axis at the target would turn each
    /// eye toward the middle of the face, even for a point straight ahead: they would cross,
    /// and slide down onto the mouth for the field below.
    fn gaze_wanted(&self) -> Quat {
        let (Some(face), Some(target)) = (self.face, self.gaze_target) else {
            return Quat::IDENTITY;
        };
        let mut pose = self.body();
        self.turn_head(&mut pose, face);
        let globals = pose.globals(&self.model);
        let (_, rotation, _) = globals[face.head].to_scale_rotation_translation();
        // From between the pivots of the eyes: one direction for both.
        let [left, right] = face.eyes.map(|eye| globals[eye].w_axis.truncate());
        let toward = rotation.inverse() * (target - (left + right) / 2.0);
        if !toward.is_finite() || toward.length_squared() < 1e-6 {
            return Quat::IDENTITY;
        }
        let yaw = toward.x.atan2(toward.z);
        let pitch = toward.y.atan2(toward.x.hypot(toward.z));
        let vertical = if pitch < 0.0 { GAZE_DOWN } else { GAZE_UP };
        let over = (yaw / GAZE_LIMIT).hypot(pitch / vertical).max(1.0);
        let (yaw, pitch) = (yaw / over, pitch / over);
        Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch)
    }

    /// The turn of the face toward the target, yaw and pitch in the model's space (it faces
    /// +Z, Y up), each within its limit; none without a target or with `head_follows` off.
    fn head_wanted(&self) -> glam::Vec2 {
        let (Some(face), Some(target), true) = (self.face, self.gaze_target, self.head_follows)
        else {
            return glam::Vec2::ZERO;
        };
        let global = self.body().globals(&self.model)[face.head];
        let (_, _, position) = global.to_scale_rotation_translation();
        let toward = target - position;
        if !toward.is_finite() || toward.length_squared() < 1e-6 {
            return glam::Vec2::ZERO;
        }
        let yaw = toward.x.atan2(toward.z);
        let pitch = toward.y.atan2(toward.x.hypot(toward.z));
        glam::Vec2::new(
            yaw.clamp(-HEAD_YAW_LIMIT, HEAD_YAW_LIMIT),
            pitch.clamp(-HEAD_PITCH_LIMIT, HEAD_PITCH_LIMIT),
        )
    }

    /// The head's turn of this frame, in the space of the head bone: the yaw and pitch of the
    /// model's space brought into it.
    fn head_turn(&self) -> Quat {
        let Some(face) = self.face else {
            return Quat::IDENTITY;
        };
        let [yaw, pitch] = self.head_angles.to_array();
        let turn = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch);
        let global = self.body().globals(&self.model)[face.head];
        let (_, rotation, _) = global.to_scale_rotation_translation();
        (rotation.inverse() * turn * rotation).normalize()
    }

    /// The direction the face looks at in this frame, in the space of the model: +Z of the
    /// model turned by the head (for the tests).
    pub fn facing(&self) -> Option<Vec3> {
        let face = self.face?;
        let global = self.pose().globals(&self.model)[face.head];
        let (_, rotation, _) = global.to_scale_rotation_translation();
        let rest = self.body().globals(&self.model)[face.head];
        let (_, rest, _) = rest.to_scale_rotation_translation();
        // What the head adds to the body's own motion, applied to the face's direction.
        Some((rotation * rest.inverse() * Vec3::Z).normalize())
    }

    /// A wait between two blinks, from a small deterministic generator.
    fn random_wait(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        let unit = (self.seed >> 8) as f32 / (1u32 << 24) as f32;
        BLINK_WAIT.0 + unit * (BLINK_WAIT.1 - BLINK_WAIT.0)
    }
}

/// Ease in and out, for the cross-fades.
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The first time where `clip` makes the eyelid `node` `height` high (its Z scale), or 0.
fn time_at_height(clip: &crate::clip::Clip, node: usize, height: f32) -> f32 {
    use crate::clip::Property;
    let Some(channel) = clip
        .channels
        .iter()
        .find(|c| c.node == node && c.property == Property::Scale)
    else {
        return 0.0;
    };
    let steps = 960;
    (0..=steps)
        .map(|i| clip.duration * i as f32 / steps as f32)
        .find(|&t| channel.sample(t).z <= height)
        .unwrap_or(0.0)
}
