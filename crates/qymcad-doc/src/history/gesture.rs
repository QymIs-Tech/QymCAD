//! The gestures of a history: opened on the head, updated frame by frame, finished as one step or dropped. See the
//! documentation of the history.

use super::{
    Arc, Change, Committed, DocState, Drafted, Edit, FrameFrom, Gesture, GestureFrame, GestureId, HeldFrame, History,
    OpName, Refusal, RunBody, Settle, Updated, draft, frame_key,
};

impl History {
    /// Opens a gesture on the head. An open gesture is finished first.
    pub fn gesture_begin(&mut self, name: OpName) -> GestureId {
        self.finish_open();
        let id = GestureId { number: self.last_gesture.number.saturating_add(1) };
        self.last_gesture = id;
        self.gesture = Some(Gesture { id, name, before: self.head.clone(), pending: self.head.clone() });
        id
    }

    /// Applies the whole request of a gesture again to the revision the gesture began on; the result is shown until
    /// the next update, the finish or the cancel.
    ///
    /// # Errors
    ///
    /// [`crate::StructureRefusal::Gone`] when `id` is not the open gesture; the [`Refusal`] of the body or the settle,
    /// or [`crate::RefusalCode::Broken`] in a debug build. The last good pending revision stays shown.
    pub fn gesture_update<A>(
        &mut self,
        id: GestureId,
        settle: &dyn Settle,
        body: &mut RunBody<'_, A>,
    ) -> Result<Updated<A>, Refusal> {
        self.gesture_frame(GestureFrame { id, from: FrameFrom::Began }, settle, body)
    }

    /// Applies the whole request of a gesture to the revision of its last update: for a request that says where things
    /// end up (a point dragged to where the pointer is), which gives the same document applied to either revision, and
    /// whose solve then starts from the last frame instead of from where the gesture began. The step the finish makes
    /// still runs from where the gesture began.
    ///
    /// # Errors
    ///
    /// As [`History::gesture_update`].
    pub fn gesture_follow<A>(
        &mut self,
        id: GestureId,
        settle: &dyn Settle,
        body: &mut RunBody<'_, A>,
    ) -> Result<Updated<A>, Refusal> {
        self.gesture_frame(GestureFrame { id, from: FrameFrom::Last }, settle, body)
    }

    /// A FRAME OF A GESTURE WHOSE CALLER HOLDS ITS WORKING STATE (a drag of sketch points: the laid-out problem and
    /// the values kept from frame to frame). `body` writes the frame into an edit of the revision of the last frame,
    /// and what it wrote is shown as it stands: no settle (the body settles what it wrote itself), no audit, no key of
    /// its content, and the values the body answers with. The revision shown is named by its own key
    /// ([`DocState::key`]), so nothing derived for it is taken for a document. The finish
    /// ([`History::gesture_finish_after`], [`History::gesture_finish`]) takes the key of what the frames left, once.
    /// Reported behaviour: a frame of a drag of a sketch of 95 curves took 0.6 ms, a third of it the key of every
    /// sketch of the document and three evaluations of every value.
    ///
    /// # Errors
    ///
    /// [`crate::StructureRefusal::Gone`] when `id` is not the open gesture; the [`Refusal`] of the body. The last frame
    /// stays shown.
    pub fn gesture_hold<A>(
        &mut self,
        id: GestureId,
        body: &mut RunBody<'_, HeldFrame<A>>,
    ) -> Result<Updated<A>, Refusal> {
        let Some(open) = self.gesture.as_ref().filter(|g| g.id == id) else {
            return Err(Refusal::gone_whole());
        };
        let last = open.pending.clone();
        let began = open.before.key;
        let mut edit = Edit::open(last.clone(), &mut self.ids, open.name.clone());
        let HeldFrame { applied, values } = body(&mut edit)?;
        let Drafted { draft, name, touched } = edit.close();
        let pending = if touched.is_empty() {
            last
        } else {
            let rev = self.fresh_rev();
            DocState {
                rev,
                doc: Arc::new(draft),
                evaluation: values,
                key: frame_key(began, rev.number),
                parts: None,
                audited: None,
            }
        };
        if let Some(open) = self.gesture.as_mut() {
            open.pending = pending.clone();
            open.name = name;
        }
        Ok(Updated { state: pending, applied })
    }

    /// One frame of the open gesture, applied to the revision `frame` names.
    fn gesture_frame<A>(
        &mut self,
        frame: GestureFrame,
        settle: &dyn Settle,
        body: &mut RunBody<'_, A>,
    ) -> Result<Updated<A>, Refusal> {
        let GestureFrame { id, from } = frame;
        let Some(open) = self.gesture.as_ref().filter(|g| g.id == id) else {
            return Err(Refusal::gone_whole());
        };
        let before = match from {
            FrameFrom::Began => open.before.clone(),
            FrameFrom::Last => open.pending.clone(),
        };
        let done = draft(&mut self.ids, &before, open.name.clone(), settle, body)?;
        let name = done.drafted.name.clone();
        let pending = self.commit(&before, done.drafted, settle)?.unwrap_or_else(|| before.clone());
        if let Some(open) = self.gesture.as_mut() {
            open.pending = pending.clone();
            open.name = name;
        }
        Ok(Updated { state: pending, applied: done.applied })
    }

    /// Commits the open gesture as one step from where it began, its last update first brought to rest by `body` and
    /// the settle: what the frames of a gesture that followed one another ([`History::gesture_follow`]) left
    /// provisional is made final here. A body or settle refused, or one that changes nothing, leaves the last update
    /// as it stood; the step is then as [`History::gesture_finish`] makes it.
    pub fn gesture_finish_after<A>(
        &mut self,
        id: GestureId,
        settle: &dyn Settle,
        body: &mut RunBody<'_, A>,
    ) -> Committed {
        if let Some(open) = self.gesture.as_ref().filter(|g| g.id == id) {
            let pending = open.pending.clone();
            let name = open.name.clone();
            if let Ok(done) = draft(&mut self.ids, &pending, name, settle, body)
                && let Ok(Some(rested)) = self.commit(&pending, done.drafted, settle)
                && let Some(open) = self.gesture.as_mut()
            {
                open.pending = rested;
            }
        }
        self.gesture_finish(id)
    }

    /// Commits the open gesture as one step from where it began to its last update. A gesture that changed nothing,
    /// or an id that is not the open gesture, makes no step.
    pub fn gesture_finish(&mut self, id: GestureId) -> Committed {
        if self.gesture.as_ref().is_none_or(|g| g.id != id) {
            return Committed::Unchanged;
        }
        let Some(pending) = self.gesture.as_ref().map(|g| g.pending.clone()) else {
            return Committed::Unchanged;
        };
        let pending = self.keyed(pending);
        let Some(mut gesture) = self.gesture.take() else {
            return Committed::Unchanged;
        };
        gesture.pending = pending;
        if gesture.pending.key == gesture.before.key {
            return Committed::Unchanged;
        }
        self.push_step(Change { name: gesture.name.clone(), before: gesture.before, after: gesture.pending.clone() });
        self.head = gesture.pending.clone();
        Committed::Step { name: gesture.name, state: gesture.pending }
    }

    /// Drops the open gesture: the head is as it was when the gesture began.
    pub fn gesture_cancel(&mut self, id: GestureId) {
        if self.gesture.as_ref().is_some_and(|g| g.id == id) {
            self.gesture = None;
        }
    }
}
